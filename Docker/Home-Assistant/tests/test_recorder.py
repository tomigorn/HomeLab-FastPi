#!/usr/bin/env python3
"""Recorder excludes must not hit anything that reads recorder history.   python3 tests/test_recorder.py"""
import unittest
from pathlib import Path

import yaml

CONFIG = Path(__file__).resolve().parent.parent / "config"
RECORDER = yaml.safe_load((CONFIG / "packages" / "recorder.yaml").read_text())["recorder"]
EXCLUDED = set(RECORDER["exclude"]["entities"])


def history_entities(node):
    if isinstance(node, dict):
        if node.get("type") in ("history-graph", "statistics-graph", "statistic", "statistics"):
            for e in node.get("entities", []):
                yield e["entity"] if isinstance(e, dict) else e
            if "entity" in node:
                yield node["entity"]
        for v in node.values():
            yield from history_entities(v)
    elif isinstance(node, list):
        for v in node:
            yield from history_entities(v)


class Recorder(unittest.TestCase):
    def test_commit_interval(self):
        self.assertEqual(RECORDER["commit_interval"], 30)

    def test_dashboard_history_cards_keep_recording(self):
        dash = yaml.safe_load((CONFIG / "ui-lovelace.yaml").read_text())
        self.assertFalse(set(history_entities(dash)) & EXCLUDED)

    def test_energy_dashboard_keeps_recording(self):
        import json
        path = CONFIG / ".storage" / "energy"
        if not path.exists():
            self.skipTest(".storage is not in git")
        energy = json.loads(path.read_text())["data"]
        used = {s.get(k) for s in energy["energy_sources"] for k in s if k.startswith("stat_")}
        used |= {d.get("stat_consumption") for d in energy["device_consumption"]}
        self.assertFalse(used & EXCLUDED)

    def test_state_only_sensors_excluded(self):
        self.assertIn("sensor.plugs_total_current_cost_rate", EXCLUDED)


if __name__ == "__main__":
    unittest.main()
