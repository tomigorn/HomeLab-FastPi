#!/usr/bin/env python3
"""Toothbrush plug schedule (taken over from the Tuya app).   python3 tests/test_toothbrush.py"""
import unittest
from pathlib import Path

import yaml

PACKAGE = Path(__file__).resolve().parent.parent / "config" / "packages" / "toothbrush.yaml"


def schedule():
    autos = yaml.safe_load(PACKAGE.read_text())["automation"]
    out = {}
    for a in autos:
        self_triggers = a["triggers"]
        assert len(self_triggers) == 1 and self_triggers[0]["trigger"] == "time", a["id"]
        assert not a.get("conditions"), a["id"]
        actions = a["actions"]
        assert len(actions) == 1, a["id"]
        out[self_triggers[0]["at"]] = (actions[0]["action"], actions[0]["target"]["entity_id"])
    return out


class Toothbrush(unittest.TestCase):
    def test_daily_on_and_off(self):
        self.assertEqual(schedule(), {
            "01:01:00": ("switch.turn_on", "switch.ikea_toothbrush"),
            "03:59:00": ("switch.turn_off", "switch.ikea_toothbrush"),
        })


if __name__ == "__main__":
    unittest.main()
