#!/usr/bin/env python3
"""ai-server's Tuya plug (sensor.ai_power) is wired in like the myStrom plugs.   python3 tests/test_ai_plug.py"""
import unittest
from pathlib import Path

import yaml

CONFIG = Path(__file__).resolve().parent.parent / "config"
PKG = CONFIG / "packages"


def load(name):
    return yaml.safe_load((PKG / name).read_text())


def text(name):
    return (PKG / name).read_text()


class AiPlug(unittest.TestCase):
    def test_plug_package_integrates_tuya_power(self):
        pkg = load("plug_ai.yaml")
        sources = {s["source"] for s in pkg["sensor"] if s.get("platform") == "integration"}
        self.assertIn("sensor.ai_power", sources)
        for period in ("weekly", "daily", "monthly", "yearly", "total"):
            self.assertEqual(pkg["utility_meter"]["ai_plug_" + period]["tariffs"], ["high", "low"])

    def test_plug_package_has_no_switch(self):
        self.assertNotIn("rest_command", load("plug_ai.yaml"))

    def test_tariff_automation_selects(self):
        auto = load("electricity.yaml")["automation"][0]
        ids = auto["actions"][0]["target"]["entity_id"]
        for period in ("weekly", "daily", "monthly", "yearly", "total"):
            self.assertIn("select.ai_plug_" + period, ids)

    def test_totals_include_ai(self):
        t = text("electricity.yaml")
        self.assertIn("sensor.ai_power", t)
        self.assertIn("sensor.ai_plug_energy_today", t)
        self.assertIn("sensor.ai_plug_cost_lifetime", t)

    def test_uptime_cutoff_above_standby(self):
        up = {b["unique_id"]: b for b in load("uptime.yaml")["template"][0]["binary_sensor"]}
        self.assertIn("> 15", up["ai_up"]["state"])

    def test_vampire_counts_ai_plug_self_draw(self):
        self.assertIn("ai_plug_self_draw_w", text("plug_vampire.yaml"))

    def test_state_only_sensors_excluded_from_recorder(self):
        ex = set(load("recorder.yaml")["recorder"]["exclude"]["entities"])
        self.assertLessEqual({"sensor.ai_plug_cost_rate_raw", "sensor.ai_plug_current_cost_rate"}, ex)

    def test_dashboard_shows_ai(self):
        d = (CONFIG / "ui-lovelace.yaml").read_text()
        for e in ("sensor.ai_power", "binary_sensor.ai_up", "sensor.ai_plug_energy_today", "sensor.ai_uptime_7d_ratio"):
            self.assertIn(e, d)


if __name__ == "__main__":
    unittest.main()
