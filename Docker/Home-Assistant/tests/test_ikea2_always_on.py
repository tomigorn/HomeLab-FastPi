#!/usr/bin/env python3
"""IKEA 2 is a router-only socket: switched back on whenever it goes off.   python3 tests/test_ikea2_always_on.py"""
import unittest
from pathlib import Path

import yaml

PACKAGE = Path(__file__).resolve().parent.parent / "config" / "packages" / "ikea2_always_on.yaml"


class Ikea2AlwaysOn(unittest.TestCase):
    def setUp(self):
        self.autos = yaml.safe_load(PACKAGE.read_text())["automation"]

    def test_one_automation(self):
        self.assertEqual(len(self.autos), 1)

    def test_triggers_on_off_and_on_start(self):
        triggers = self.autos[0]["triggers"]
        state = [t for t in triggers if t["trigger"] == "state"]
        self.assertEqual(len(state), 1)
        self.assertEqual(state[0]["entity_id"], "switch.ikea_2")
        self.assertEqual(state[0]["to"], "off")
        self.assertIn({"trigger": "homeassistant", "event": "start"}, triggers)

    def test_turns_ikea_2_on(self):
        actions = self.autos[0]["actions"]
        self.assertEqual(actions, [{"action": "switch.turn_on", "target": {"entity_id": "switch.ikea_2"}}])


if __name__ == "__main__":
    unittest.main()
