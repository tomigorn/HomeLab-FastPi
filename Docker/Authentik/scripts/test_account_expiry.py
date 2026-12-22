"""Tests for account-expiry.py (which accounts are due). Run: python3 -m unittest discover -s Docker/Authentik/scripts"""
import importlib.util
import unittest
from datetime import datetime
from pathlib import Path
from zoneinfo import ZoneInfo

spec = importlib.util.spec_from_file_location("account_expiry", Path(__file__).parent / "account-expiry.py")
ae = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ae)


def at(text):
    return datetime.fromisoformat(text).replace(tzinfo=ZoneInfo("Europe/Zurich"))


class DueTest(unittest.TestCase):
    def test_not_due_before_the_evening_of_the_end_date(self):
        self.assertFalse(ae.is_due("2030-01-05", at("2030-01-04T22:20")))
        self.assertFalse(ae.is_due("2030-01-05", at("2030-01-05T21:59")))

    def test_due_from_22_00_on_the_end_date(self):
        self.assertTrue(ae.is_due("2030-01-05", at("2030-01-05T22:20")))
        self.assertTrue(ae.is_due("2030-01-05", at("2030-01-06T04:40")))

    def test_time_is_zurich_whatever_the_clock_zone(self):
        self.assertTrue(ae.is_due("2030-01-05", datetime(2030, 1, 5, 21, 20, tzinfo=ZoneInfo("UTC"))))
        self.assertFalse(ae.is_due("2030-01-05", datetime(2030, 1, 5, 20, 20, tzinfo=ZoneInfo("UTC"))))

    def test_unreadable_date_is_an_error_not_a_guess(self):
        for value in ("5.1.2030", "2030-13-01", "", 20300105, None):
            with self.assertRaises(ValueError):
                ae.is_due(value, at("2031-01-01T00:00"))


class ProtectedTest(unittest.TestCase):
    def test_owner_and_superusers_are_never_touched(self):
        self.assertTrue(ae.is_protected("tomigorn", False))
        self.assertTrue(ae.is_protected("akadmin", False))
        self.assertTrue(ae.is_protected("someone", True))
        self.assertFalse(ae.is_protected("someone", False))


if __name__ == "__main__":
    unittest.main()
