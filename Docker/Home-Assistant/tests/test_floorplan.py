#!/usr/bin/env python3
"""Grundriss view: plan images, entities on the plan, room sizes of the SVG.   python3 tests/test_floorplan.py"""
import json
import re
import unittest
from pathlib import Path

import yaml

CONFIG = Path(__file__).resolve().parent.parent / "config"
DASHBOARD = CONFIG / "ui-grundriss.yaml"
REGISTRY = CONFIG / ".storage" / "core.entity_registry"
X_CM = 92

ON_PLAN = {
    "sensor.wohnzimmer_temp_humid_temperature", "sensor.wohnzimmer_temp_humid_humidity",
    "sensor.wc_clock_temp_humid_wc_temperature", "sensor.wc_clock_temp_humid_wc_humidity",
    "sensor.dusche_temp_humid_temperature", "sensor.dusche_temp_humid_humidity",
    "sensor.esszimmer_temp_humid_temperature", "sensor.esszimmer_temp_humid_humidity",
    "sensor.esszimmer_temp_humid_pressure",
    "binary_sensor.schlafzimmer_tomas_window_sensor_tomas",
    "switch.ikea_2", "switch.ikea_toothbrush", "binary_sensor.vibration_server_cabinet",
    "binary_sensor.ai_up", "sensor.ai_power",
    "sensor.fastpi_plug_power", "sensor.beefy_plug_power", "sensor.tower_plug_power",
    "binary_sensor.fastpi_up", "binary_sensor.beefy_up", "binary_sensor.tower_up",
}
BATTERIES = {
    "sensor.wohnzimmer_temp_humid_battery", "sensor.wc_clock_temp_humid_wc_battery",
    "sensor.dusche_temp_humid_battery", "sensor.esszimmer_temp_humid_battery",
    "sensor.schlafzimmer_tomas_window_sensor_tomas_battery",
}
# room id in the SVG: (labelled width, labelled depth) in x, None = not labelled
LABELLED = {
    "schlafzimmer_tomas": (3.717, 3.598), "schlafzimmer_rafi": (4.411, 3.573),
    "wohnzimmer": (3.76, 5.78), "reduit": (1.5, 0.85), "eingang": (None, 1.321),
}


def entities(node):
    found = set()
    if isinstance(node, dict):
        for k, v in node.items():
            if k == "entity" and isinstance(v, str):
                found.add(v)
            found |= entities(v)
    elif isinstance(node, list):
        for v in node:
            found |= entities(v)
    return found


class AnyTag(yaml.SafeLoader):
    pass


AnyTag.add_multi_constructor("!", lambda loader, suffix, node: None)


class Floorplan(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        views = yaml.safe_load(DASHBOARD.read_text())["views"]
        cls.view = next((v for v in views if v.get("path") == "grundriss"), None)

    def card(self):
        self.assertIsNotNone(self.view, "no view with path grundriss")
        cards = [c for c in self.view["cards"] if c["type"] == "picture-elements"]
        self.assertEqual(len(cards), 1)
        return cards[0]

    def test_own_sidebar_dashboard(self):
        conf = yaml.load((CONFIG / "configuration.yaml").read_text(), Loader=AnyTag)
        self.assertEqual(conf["lovelace"]["dashboards"]["wohnung-grundriss"], {
            "mode": "yaml", "filename": "ui-grundriss.yaml", "title": "Grundriss",
            "icon": "mdi:floor-plan", "show_in_sidebar": True})

    def test_not_in_electricity_dashboard(self):
        views = yaml.safe_load((CONFIG / "ui-lovelace.yaml").read_text())["views"]
        self.assertNotIn("grundriss", [v.get("path") for v in views])

    def test_cabinet_tap_opens_uptime_hold_opens_vibration(self):
        icons = [e for c in self.card()["elements"] if c["type"] == "conditional"
                 for e in c["elements"] if e.get("entity") == "binary_sensor.vibration_server_cabinet"]
        self.assertEqual(len(icons), 2)
        for e in icons:
            self.assertEqual(e["tap_action"], {"action": "navigate", "navigation_path": "/lovelace/uptime"})
            self.assertEqual(e["hold_action"], {"action": "more-info"})

    def test_server_lines_green_up_grey_down(self):
        for host in ("fastpi", "beefy", "tower"):
            up = {"condition": "state", "entity": f"binary_sensor.{host}_up"}
            for cond, colour in (({**up, "state": "on"}, "green"), ({**up, "state_not": "on"}, "secondary-text")):
                rows = [c for c in self.card()["elements"] if c["type"] == "conditional" and cond in c["conditions"]]
                self.assertEqual(len(rows), 1, f"{host} {cond}")
                label = rows[0]["elements"][0]
                self.assertEqual(label["entity"], f"sensor.{host}_plug_power")
                self.assertIn(colour, label["style"]["color"])
                if colour == "green":
                    self.assertIn("color-mix(in srgb, var(--green-color", label["style"]["color"])
                    self.assertIn("var(--primary-text-color", label["style"]["color"])

    def test_images_exist(self):
        card = self.card()
        self.assertEqual(card["image"], "/local/grundriss-light.svg")
        self.assertEqual(card["dark_mode_image"], "/local/grundriss-dark.svg")
        for name in ("grundriss-light.svg", "grundriss-dark.svg"):
            self.assertTrue((CONFIG / "www" / name).is_file(), name)

    def test_all_sensors_and_devices_on_the_plan(self):
        self.assertEqual(ON_PLAN | BATTERIES, entities(self.card()["elements"]))

    def test_low_battery_only_below_20(self):
        for el in self.card()["elements"]:
            conds = el.get("conditions", []) if el["type"] == "conditional" else []
            for c in conds:
                if c.get("entity") in BATTERIES:
                    self.assertEqual((c["condition"], c["below"]), ("numeric_state", 20))

    def test_window_open_is_red_with_state_text(self):
        window = "binary_sensor.schlafzimmer_tomas_window_sensor_tomas"
        opened = [el for el in self.card()["elements"] if el["type"] == "conditional"
                  and {"condition": "state", "entity": window, "state": "on"} in el["conditions"]]
        self.assertEqual(len(opened), 1)
        text = json.dumps(opened[0]["elements"])
        self.assertIn("mdi:window-open-variant", text)
        self.assertIn('"type": "state-label", "entity": "%s"' % window, text)
        self.assertIn("red", text)

    @unittest.skipUnless(REGISTRY.is_file(), "entity registry only on fastpi")
    def test_entities_exist(self):
        reg = json.loads(REGISTRY.read_text())["data"]["entities"]
        known = {e["entity_id"] for e in reg if not e.get("disabled_by")}
        self.assertEqual(set(), entities(self.card()["elements"]) - known)

    def test_small_rooms_use_callout_boxes(self):
        svg = (CONFIG / "www" / "grundriss-light.svg").read_text()
        w, h = map(float, re.search(r'viewBox="0 0 ([\d.]+) ([\d.]+)"', svg).groups())
        for room, entity in (("wc", "sensor.wc_clock_temp_humid_wc_temperature"),
                             ("dusche", "sensor.dusche_temp_humid_temperature")):
            m = re.search(rf'<rect id="box-{room}" x="([\d.]+)" y="([\d.]+)" width="([\d.]+)" height="([\d.]+)"', svg)
            self.assertIsNotNone(m, f"box-{room}")
            x, y, bw, bh = map(float, m.groups())
            el = next(e for e in self.card()["elements"] if e.get("entity") == entity)
            left, top = (float(el["style"][k].rstrip("%")) for k in ("left", "top"))
            self.assertTrue(x / w * 100 < left < (x + bw) / w * 100, f"{room} left {left}")
            self.assertTrue(y / h * 100 < top < (y + bh) / h * 100, f"{room} top {top}")

    def test_svg_room_sizes_within_5_percent(self):
        for theme in ("light", "dark"):
            svg = (CONFIG / "www" / f"grundriss-{theme}.svg").read_text()
            for room, dims in LABELLED.items():
                m = re.search(rf'<polygon id="room-{room}" points="([^"]+)"', svg)
                self.assertIsNotNone(m, f"{theme}: room-{room}")
                pts = [tuple(map(float, p.split(","))) for p in m.group(1).split()]
                xs, ys = [p[0] for p in pts], [p[1] for p in pts]
                for got, want in ((max(xs) - min(xs), dims[0]), (max(ys) - min(ys), dims[1])):
                    if want:
                        self.assertAlmostEqual(got / X_CM / want, 1, delta=0.05, msg=f"{theme} {room}")


if __name__ == "__main__":
    unittest.main()
