"""Tests for mam-watch.py. Run: python3 -m unittest discover -s Docker/mouse/scripts"""
import importlib.util
import unittest
from pathlib import Path

_spec = importlib.util.spec_from_file_location("mam_watch", Path(__file__).parent / "mam-watch.py")
mw = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(mw)

H = 3600.0
NOW = 1_800_000_000.0


def iso(epoch):
    import datetime
    return datetime.datetime.fromtimestamp(epoch, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.1234567Z")


def indexer(enable=True, id=1, name="MyAnonamouse"):
    return {"id": id, "name": name, "enable": enable}


def status(initial=None, till=None, level=0, id=1):
    return {"indexerId": id, "initialFailure": initial, "mostRecentFailure": initial, "disabledTill": till, "escalationLevel": level}


class AssessTest(unittest.TestCase):
    def test_healthy_without_status(self):
        self.assertEqual(mw.assess([indexer()], [], NOW).down, False)

    def test_status_entry_with_nothing_set_is_healthy(self):
        self.assertFalse(mw.assess([indexer()], [status()], NOW).down)

    def test_disabled_till_in_the_future_is_down(self):
        a = mw.assess([indexer()], [status(initial=iso(NOW - 8 * H), till=iso(NOW + H), level=3)], NOW)
        self.assertTrue(a.down)
        self.assertAlmostEqual(a.since, NOW - 8 * H, delta=1)

    def test_escalation_alone_is_down(self):
        self.assertTrue(mw.assess([indexer()], [status(initial=iso(NOW - H), level=2)], NOW).down)

    def test_disabled_till_in_the_past_without_failure_is_healthy(self):
        self.assertFalse(mw.assess([indexer()], [status(till=iso(NOW - H))], NOW).down)

    def test_indexer_switched_off_is_down_without_timestamp(self):
        a = mw.assess([indexer(enable=False)], [], NOW)
        self.assertTrue(a.down)
        self.assertIsNone(a.since)

    def test_missing_indexer_is_down(self):
        self.assertTrue(mw.assess([indexer(name="Other", id=2)], [], NOW).down)

    def test_other_indexers_do_not_count(self):
        self.assertFalse(mw.assess([indexer(), indexer(name="Other", id=2)], [status(initial=iso(NOW - 9 * H), level=4, id=2)], NOW).down)


class DecideTest(unittest.TestCase):
    def down(self, since=None):
        return mw.Assessment(True, since, "failing")

    UP = mw.Assessment(False, None, "")

    def test_under_six_hours_no_alert(self):
        msgs, st = mw.decide(self.down(NOW - 5 * H), {}, NOW)
        self.assertEqual(msgs, [])
        self.assertFalse(st["alerted"])

    def test_over_six_hours_one_alert(self):
        msgs, st = mw.decide(self.down(NOW - 7 * H), {}, NOW)
        self.assertEqual(len(msgs), 1)
        self.assertTrue(st["alerted"])

    def test_no_repeat(self):
        _, st = mw.decide(self.down(NOW - 7 * H), {}, NOW)
        msgs, st = mw.decide(self.down(NOW - 7 * H), st, NOW + 600)
        self.assertEqual(msgs, [])
        self.assertTrue(st["alerted"])
        msgs, _ = mw.decide(self.down(NOW - 7 * H), st, NOW + 30 * H)
        self.assertEqual(msgs, [])

    def test_recovery_message_after_alert(self):
        _, st = mw.decide(self.down(NOW - 7 * H), {}, NOW)
        msgs, st = mw.decide(self.UP, st, NOW + 3 * H)
        self.assertEqual(len(msgs), 1)
        self.assertIn("back", msgs[0])
        self.assertIn("10 h", msgs[0])
        self.assertEqual(st, {})

    def test_recovery_is_silent_without_alert(self):
        _, st = mw.decide(self.down(NOW - 2 * H), {}, NOW)
        msgs, st = mw.decide(self.UP, st, NOW + H)
        self.assertEqual(msgs, [])
        self.assertEqual(st, {})

    def test_alerts_again_after_a_recovery(self):
        _, st = mw.decide(self.down(NOW - 7 * H), {}, NOW)
        _, st = mw.decide(self.UP, st, NOW + H)
        msgs, _ = mw.decide(self.down(NOW + 2 * H - 7 * H), st, NOW + 2 * H)
        self.assertEqual(len(msgs), 1)

    def test_without_timestamp_counts_from_first_pass(self):
        msgs, st = mw.decide(self.down(None), {}, NOW)
        self.assertEqual(msgs, [])
        self.assertEqual(st["since"], NOW)
        msgs, st = mw.decide(self.down(None), st, NOW + 6 * H + 60)
        self.assertEqual(len(msgs), 1)

    def test_exactly_six_hours_is_not_yet_over(self):
        msgs, _ = mw.decide(self.down(NOW - 6 * H), {}, NOW)
        self.assertEqual(msgs, [])

    def test_healthy_and_quiet_keeps_empty_state(self):
        self.assertEqual(mw.decide(self.UP, {}, NOW), ([], {}))


class MessageTest(unittest.TestCase):
    def test_alert_names_the_fix(self):
        m = mw.alert_message(mw.Assessment(True, NOW - 7 * H, "disabled till 12:00, escalation 3"), NOW)
        self.assertIn("MyAnonamouse", m)
        self.assertIn("7 h", m)
        self.assertIn("New MAM session", m)
        self.assertIn("Docker/mouse/README.md", m)
        self.assertIn("cache", m)
        self.assertIn("disabled till 12:00", m)

    def test_alert_escapes_html(self):
        self.assertIn("&lt;x&gt;", mw.alert_message(mw.Assessment(True, NOW - 7 * H, "<x>"), NOW))


class ParseTsTest(unittest.TestCase):
    def test_seven_digit_fraction_and_z(self):
        self.assertAlmostEqual(mw.parse_ts("2026-12-06T10:00:00.1234567Z"), 1796551200.123456, delta=1)

    def test_none_and_garbage(self):
        self.assertIsNone(mw.parse_ts(None))
        self.assertIsNone(mw.parse_ts("nope"))


if __name__ == "__main__":
    unittest.main()
