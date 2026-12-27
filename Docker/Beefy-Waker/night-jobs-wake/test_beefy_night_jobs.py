#!/usr/bin/env python3
"""beefy-night-jobs: the poll keeps beefy's last files-waiting counts without waking it; a night-job wake skips only on a fresh count of 0, anything unknown or stale wakes.
Usage: python3 test_beefy_night_jobs.py"""
import contextlib
import importlib.machinery
import importlib.util
import io
import json
import pathlib
import tempfile
import time
import unittest

HERE = pathlib.Path(__file__).resolve().parent
loader = importlib.machinery.SourceFileLoader("bnj", str(HERE / "beefy-night-jobs"))
spec = importlib.util.spec_from_loader("bnj", loader)
bnj = importlib.util.module_from_spec(spec)
loader.exec_module(bnj)

NOW = 1_796_000_000.0


def counted(hours_ago, **jobs):
    t = time.strftime("%Y-%m-%dT%H:%M:%S+00:00", time.gmtime(NOW - hours_ago * 3600))
    return json.dumps({"updated": t, **jobs})


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.cache = pathlib.Path(self.tmp.name) / "waiting-files.json"
        self.calls = []

    def tearDown(self):
        self.tmp.cleanup()

    def env(self, up, remote=None, wake_rc=0):
        remote = counted(1, chapters=5, **{"pgs-subtitles": 0}) if remote is None else remote

        def is_up():
            self.calls.append("status")
            return up

        def fetch():
            self.calls.append("ssh")
            if isinstance(remote, Exception):
                raise remote
            return remote

        def wake():
            self.calls.append("wake")
            return wake_rc
        return dict(is_up=is_up, fetch=fetch, wake=wake, cache=self.cache, now=lambda: NOW)

    def wake(self, job, up=False, wake_rc=0, **kw):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            rc = bnj.wake_if_waiting(job, **dict(self.env(up, wake_rc=wake_rc), **kw))
        return rc, out.getvalue() + err.getvalue()


class Poll(Base):
    def test_awake_beefy_counts_are_cached(self):
        self.assertEqual(bnj.poll(**self.env(True)), 0)
        self.assertEqual(json.loads(self.cache.read_text())["chapters"], 5)

    def test_asleep_beefy_is_not_contacted_and_cache_kept(self):
        self.cache.write_text(counted(1, chapters=7))
        self.assertEqual(bnj.poll(**self.env(False)), 0)
        self.assertEqual(self.calls, ["status"])
        self.assertEqual(json.loads(self.cache.read_text())["chapters"], 7)

    def test_unreadable_answer_keeps_the_cache(self):
        self.cache.write_text(counted(1, chapters=7))
        for bad in ("not json", '{"chapters": 1}', counted(1, chapters="x"), counted(1, chapters=-1), counted(1, chapters=True), bnj.FetchError("ssh failed")):
            self.assertEqual(bnj.poll(**self.env(True, remote=bad)), 1, bad)
            self.assertEqual(json.loads(self.cache.read_text())["chapters"], 7)

    def test_a_job_left_out_by_beefy_is_still_a_valid_answer(self):
        self.assertEqual(bnj.poll(**self.env(True, remote=counted(1, chapters=3))), 0)
        self.assertNotIn("pgs-subtitles", json.loads(self.cache.read_text()))


class Wake(Base):
    def test_files_waiting_and_beefy_asleep_wakes(self):
        self.cache.write_text(counted(2, chapters=4))
        rc, out = self.wake("chapters")
        self.assertEqual(rc, 0)
        self.assertEqual(self.calls, ["status", "wake"])
        self.assertIn("4 chapters file(s) waiting", out)

    def test_fresh_count_of_zero_skips_the_wake_and_says_why(self):
        self.cache.write_text(counted(2, chapters=0))
        rc, out = self.wake("chapters")
        self.assertEqual(rc, 0)
        self.assertNotIn("wake", self.calls)
        self.assertIn("no chapters files waiting", out)
        self.assertIn("beefy stays off", out)

    def test_each_job_reads_its_own_count(self):
        self.cache.write_text(counted(2, chapters=0, **{"pgs-subtitles": 9}))
        self.wake("chapters")
        self.assertNotIn("wake", self.calls)
        self.wake("pgs-subtitles")
        self.assertIn("wake", self.calls)

    def test_no_cache_yet_wakes(self):
        rc, out = self.wake("chapters")
        self.assertIn("wake", self.calls)
        self.assertIn("fail open", out)

    def test_unreadable_cache_wakes(self):
        self.cache.write_text("garbage")
        self.wake("chapters")
        self.assertIn("wake", self.calls)

    def test_job_missing_from_the_count_wakes(self):
        self.cache.write_text(counted(2, chapters=0))
        rc, out = self.wake("pgs-subtitles")
        self.assertIn("wake", self.calls)
        self.assertIn("fail open", out)

    def test_count_without_time_zone_wakes(self):
        self.cache.write_text(json.dumps({"updated": "2026-12-04T09:00:00", "chapters": 0}))
        self.wake("chapters")
        self.assertIn("wake", self.calls)

    def test_stale_zero_count_wakes_and_says_stale(self):
        self.cache.write_text(counted(27, chapters=0))
        rc, out = self.wake("chapters")
        self.assertIn("wake", self.calls)
        self.assertIn("stale", out)

    def test_zero_count_from_25_hours_ago_still_skips(self):
        self.cache.write_text(counted(25, chapters=0))
        self.wake("chapters")
        self.assertNotIn("wake", self.calls)

    def test_beefy_awake_is_left_to_its_own_timer(self):
        self.cache.write_text(counted(1, chapters=3))
        rc, out = self.wake("chapters", up=True)
        self.assertEqual(rc, 0)
        self.assertNotIn("wake", self.calls)
        self.assertIn("beefy is up", out)

    def test_dry_run_never_wakes(self):
        for text in (counted(1, chapters=3), counted(30, chapters=0), None):
            if text is None:
                self.cache.unlink(missing_ok=True)
            else:
                self.cache.write_text(text)
            rc, out = self.wake("chapters", dry_run=True)
            self.assertEqual(rc, 0)
            self.assertIn("would wake", out)
        self.assertNotIn("wake", self.calls)

    def test_failed_wake_fails_the_unit(self):
        self.cache.write_text(counted(1, chapters=1))
        rc, _ = self.wake("chapters", wake_rc=1)
        self.assertEqual(rc, 1)


class Cli(unittest.TestCase):
    def test_unknown_job_is_a_usage_error(self):
        with contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(bnj.main(["wake", "upscale"]), 2)
            self.assertEqual(bnj.main([]), 2)


class AirDay(unittest.TestCase):
    """Air-day check (HomeLab-BeefyServer docs/specs/air-day-check.md): wake only for today's pending episodes, fail closed, the search answer updates the cache."""

    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.cache = pathlib.Path(self.tmp.name) / "air-day.json"
        self.calls = []
        self.now = 1_799_049_600.0  # 2027-01-04 09:00 Zurich
        self.hour = 9

    def tearDown(self):
        self.tmp.cleanup()

    def put(self, day="2027-01-04", pending=1, later=()):
        self.cache.write_text(json.dumps({"updated": day + "T05:00:00+01:00", "day": day, "pending": pending, "episodes": ["Harry Potter S01E03"] * pending,
                                          "later": [{"episode": "Late Show S01E01", "air": a} for a in later]}))

    def run_air(self, up=False, answer=None, search_rc=0, dry_run=False, wait_ok=True):
        answer = json.dumps({"updated": "2027-01-04T09:01:00+01:00", "day": "2027-01-04", "pending": 0, "episodes": []}) if answer is None else answer

        def is_up():
            self.calls.append("status")
            return up

        def wake():
            self.calls.append("wake")
            return 0

        def wait_up():
            self.calls.append("wait")
            return wait_ok

        def run_search():
            self.calls.append("search")
            return search_rc, "air-day: Harry Potter S01E03: grabbed (x)\n" + answer + "\n"
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            rc = bnj.air_day(is_up=is_up, wake=wake, wait_up=wait_up, run_search=run_search, air_cache=self.cache, today=lambda: "2027-01-04", dry_run=dry_run,
                             now=lambda: self.now, hour=lambda: self.hour)
        return rc, out.getvalue()

    def test_no_list_from_beefy_never_wakes(self):
        rc, text = self.run_air()
        self.assertEqual((rc, self.calls), (0, []))
        self.assertIn("fail closed", text)

    def test_list_of_another_day_never_wakes_after_the_first_slot(self):
        self.put(day="2027-01-03")
        self.hour = 11
        rc, text = self.run_air()
        self.assertEqual((rc, self.calls), (0, []))
        self.assertIn("2027-01-03", text)

    def test_list_of_yesterday_wakes_once_at_the_first_slot_to_refresh(self):
        self.put(day="2027-01-03", pending=0)
        self.hour = 7
        rc, text = self.run_air()
        self.assertEqual(self.calls, ["status", "wake", "wait", "search"])
        self.assertEqual(json.loads(self.cache.read_text())["day"], "2027-01-04")

    def test_an_episode_listed_later_that_has_aired_now_wakes(self):
        self.put(pending=0, later=["2027-01-04T07:30:00Z"])
        self.run_air()
        self.assertIn("search", self.calls)

    def test_an_episode_listed_later_that_has_not_aired_never_wakes(self):
        self.put(pending=0, later=["2027-01-04T20:00:00Z"])
        rc, text = self.run_air()
        self.assertEqual(self.calls, [])
        self.assertIn("later", text)

    def test_nothing_pending_never_wakes(self):
        self.put(pending=0)
        self.assertEqual(self.run_air(), (0, "nothing to find today (list 2027-01-04T05:00:00+01:00): beefy stays off\n"))
        self.assertEqual(self.calls, [])

    def test_pending_asleep_wakes_searches_and_updates_the_cache(self):
        self.put()
        rc, text = self.run_air()
        self.assertEqual(rc, 0)
        self.assertEqual(self.calls, ["status", "wake", "wait", "search"])
        self.assertEqual(json.loads(self.cache.read_text())["pending"], 0)
        self.assertIn("grabbed", text)

    def test_beefy_up_searches_without_a_wake(self):
        self.put()
        self.run_air(up=True)
        self.assertEqual(self.calls, ["status", "search"])

    def test_beefy_not_up_after_the_wake_is_an_error(self):
        self.put()
        rc, _ = self.run_air(wait_ok=False)
        self.assertEqual(rc, 1)
        self.assertNotIn("search", self.calls)

    def test_search_failure_keeps_the_cache(self):
        self.put()
        rc, _ = self.run_air(search_rc=1, answer="garbage")
        self.assertEqual(rc, 1)
        self.assertEqual(json.loads(self.cache.read_text())["pending"], 1)

    def test_dry_run_neither_wakes_nor_searches(self):
        self.put()
        rc, text = self.run_air(dry_run=True)
        self.assertEqual((rc, self.calls), (0, []))
        self.assertIn("would", text)

    def test_poll_copies_the_air_day_list(self):
        wf = pathlib.Path(self.tmp.name) / "waiting-files.json"
        listing = json.dumps({"updated": "2027-01-04T05:00:00+01:00", "day": "2027-01-04", "pending": 2, "episodes": ["a", "b"]})
        with contextlib.redirect_stdout(io.StringIO()):
            rc = bnj.poll(is_up=lambda: True, fetch=lambda: counted(0, chapters=0), cache=wf, fetch_air=lambda: listing, air_cache=self.cache)
        self.assertEqual(rc, 0)
        self.assertEqual(json.loads(self.cache.read_text())["pending"], 2)

    def test_ssh_search_retries_while_sshd_comes_up(self):
        calls = []

        def fake_run(cmd, **kw):
            calls.append(cmd)
            import subprocess
            if len(calls) < 3:
                return subprocess.CompletedProcess(cmd, 255, "", "Connection refused")
            return subprocess.CompletedProcess(cmd, 0, '{"x": 1}', "")
        rc, out = bnj.ssh_air_search(run=fake_run, sleep=lambda s: None)
        self.assertEqual((rc, len(calls)), (0, 3))

    def test_ssh_search_timeout_is_an_error_not_a_crash(self):
        import subprocess

        def fake_run(cmd, **kw):
            raise subprocess.TimeoutExpired(cmd, 1800)
        rc, out = bnj.ssh_air_search(run=fake_run, sleep=lambda s: None)
        self.assertEqual(rc, 124)
        self.assertIn("timed out", out)

    def test_poll_keeps_the_air_day_cache_on_a_bad_list(self):
        self.put(pending=3)
        wf = pathlib.Path(self.tmp.name) / "waiting-files.json"
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            bnj.poll(is_up=lambda: True, fetch=lambda: counted(0, chapters=0), cache=wf, fetch_air=lambda: "{", air_cache=self.cache)
        self.assertEqual(json.loads(self.cache.read_text())["pending"], 3)


if __name__ == "__main__":
    unittest.main()
