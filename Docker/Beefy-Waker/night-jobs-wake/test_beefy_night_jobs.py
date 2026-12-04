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


if __name__ == "__main__":
    unittest.main()
