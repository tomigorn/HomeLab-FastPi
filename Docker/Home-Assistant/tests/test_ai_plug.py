#!/usr/bin/env python3
"""ai-server's Tuya plug (sensor.ai_power) has its own meters and its own dashboard view, and stays out of the shared totals.   python3 tests/test_ai_plug.py"""
import unittest
from pathlib import Path

import yaml

CONFIG = Path(__file__).resolve().parent.parent / "config"
PKG = CONFIG / "packages"
SHARED = ("electricity.yaml", "plug_vampire.yaml", "uptime.yaml")


def load(name):
    return yaml.safe_load((PKG / name).read_text())


def text(name):
    return (PKG / name).read_text()


def view(path):
    views = yaml.safe_load((CONFIG / "ui-lovelace.yaml").read_text())["views"]
    return next((v for v in views if v.get("path") == path), None)


def walk(node):
    yield node
    if isinstance(node, dict):
        for v in node.values():
            yield from walk(v)
    elif isinstance(node, list):
        for v in node:
            yield from walk(v)


class AiPlug(unittest.TestCase):
    def test_plug_package_integrates_tuya_power(self):
        pkg = load("plug_ai.yaml")
        sources = {s["source"] for s in pkg["sensor"] if s.get("platform") == "integration"}
        self.assertIn("sensor.ai_power", sources)
        for period in ("weekly", "daily", "monthly", "yearly", "total"):
            self.assertEqual(pkg["utility_meter"]["ai_plug_" + period]["tariffs"], ["high", "low"])

    def test_plug_package_has_no_switch(self):
        self.assertNotIn("rest_command", load("plug_ai.yaml"))

    def test_ai_tariff_selects_flipped_by_own_automation(self):
        autos = load("plug_ai.yaml").get("automation", [])
        ids = [i for a in autos for act in a["actions"] for i in act.get("target", {}).get("entity_id", [])]
        for period in ("weekly", "daily", "monthly", "yearly", "total"):
            self.assertIn("select.ai_plug_" + period, ids)

    def test_shared_files_have_no_ai(self):
        for name in SHARED:
            self.assertNotRegex(text(name), r"sensor\.ai_|ai_plug|ai_up|ai_uptime|select\.ai_", name)
        self.assertNotIn("ai_plug_self_draw_w", text("plug_vampire.yaml"))

    def test_vampire_fixed_part_as_before(self):
        self.assertIn("+ 0.4 + 2.0 + 0.4", text("plug_vampire.yaml"))
        self.assertNotIn("+ 1.2", text("plug_vampire.yaml"))

    def test_ai_up_and_uptime_in_ai_package(self):
        pkg = load("plug_ai.yaml")
        up = {b["unique_id"]: b for b in pkg["template"][1]["binary_sensor"]}
        self.assertIn("> 15", up["ai_up"]["state"])
        names = {s.get("unique_id") for s in pkg["sensor"] if s.get("platform") == "history_stats"}
        self.assertEqual(names, {"ai_uptime_today", "ai_uptime_today_ratio", "ai_uptime_24h", "ai_uptime_7d_ratio"})

    def test_own_cost_and_standby_sensors(self):
        pkg = load("plug_ai.yaml")
        ids = {s["unique_id"] for t in pkg["template"] for k in ("sensor", "binary_sensor") for s in t.get(k, [])}
        self.assertTrue({"ai_plug_current_cost_rate", "ai_plug_cost_today", "ai_up"} <= ids)

    def test_state_only_sensors_excluded_from_recorder(self):
        ex = set(load("recorder.yaml")["recorder"]["exclude"]["entities"])
        self.assertLessEqual({"sensor.ai_plug_cost_rate_raw", "sensor.ai_plug_current_cost_rate"}, ex)

    def test_shared_dashboard_views_have_no_ai(self):
        views = yaml.safe_load((CONFIG / "ui-lovelace.yaml").read_text())["views"]
        for v in views:
            # grundriss: ai-server's icon + watts on the floor plan, no totals (owner 2026-12-24)
            if v["path"] in ("ai", "grundriss"):
                continue
            self.assertNotRegex(yaml.dump(v), r"sensor\.ai_|ai_plug|binary_sensor\.ai_|switch\.ai_", v["path"])

    def test_ai_view_cards(self):
        v = view("ai")
        self.assertEqual(v["title"], "AI-Server")
        dumped = yaml.dump(v)
        for e in ("sensor.ai_power", "binary_sensor.ai_up", "sensor.ai_plug_energy_today", "sensor.ai_plug_energy_this_week",
                  "sensor.ai_plug_energy_this_month", "sensor.ai_plug_energy_this_year", "sensor.ai_plug_cost_today",
                  "sensor.ai_plug_cost_this_year", "sensor.ai_uptime_7d_ratio", "sensor.ai_uptime_24h",
                  "sensor.ai_plug_current_cost_rate", "switch.ai_socket"):
            self.assertIn(e, dumped)
        hours = {n.get("hours_to_show") for n in walk(v) if isinstance(n, dict) and n.get("type") == "history-graph"}
        self.assertLessEqual({24, 168}, hours)
        self.assertIn("https://grafana.holy-grail.ch/d/ai-stats", dumped)
        md = " ".join(n["content"] for n in walk(v) if isinstance(n, dict) and n.get("type") == "markdown")
        for ref in ("7.1", "238", "224", "243", "1.8 Wh"):
            self.assertIn(ref, md)

    def test_ai_view_plug_state_read_only(self):
        for n in walk(view("ai")):
            if isinstance(n, dict) and n.get("entity") == "switch.ai_socket":
                self.assertEqual(n["tap_action"], {"action": "none"})
                self.assertEqual(n.get("hold_action", {"action": "none"}), {"action": "none"})

    def test_no_switch_service_in_ai_view(self):
        self.assertNotRegex(yaml.dump(view("ai")), r"toggle|turn_on|turn_off|call-service|perform-action")


if __name__ == "__main__":
    unittest.main()
