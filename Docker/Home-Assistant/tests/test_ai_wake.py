#!/usr/bin/env python3
"""AI-Server-Waker's plug power-cycle (packages/ai_wake.yaml).   python3 tests/test_ai_wake.py"""
import unittest
from pathlib import Path

import yaml

CONFIG = Path(__file__).resolve().parent.parent / "config"
PKG = CONFIG / "packages" / "ai_wake.yaml"


class Loader(yaml.SafeLoader):
    pass


Loader.add_constructor("!secret", lambda loader, node: "!secret " + loader.construct_scalar(node))


def pkg():
    return yaml.load(PKG.read_text(), Loader=Loader)


def automation(aid):
    return next(a for a in pkg()["automation"] if a["id"] == aid)


def entities(steps):
    out = []
    for s in steps:
        t = s.get("target", {}).get("entity_id")
        out += t if isinstance(t, list) else [t] if t else []
    return out


class AiWake(unittest.TestCase):
    def test_webhook_is_local_post_only_with_secret_id(self):
        trig = automation("ai_wake_plug_cycle")["triggers"][0]
        self.assertEqual(trig["trigger"], "webhook")
        self.assertEqual(trig["webhook_id"], "!secret ai_wake_cycle_webhook")
        self.assertEqual(trig["allowed_methods"], ["POST"])
        self.assertIs(trig["local_only"], True)

    def test_cycle_is_off_60s_on_and_runs_once_at_a_time(self):
        a = automation("ai_wake_plug_cycle")
        self.assertEqual(a["mode"], "single")
        steps = [s for s in a["actions"] if s.get("action", "").startswith("switch.") or "delay" in s]
        self.assertEqual([s.get("action") or "delay" for s in steps], ["switch.turn_off", "delay", "switch.turn_on"])
        self.assertEqual(steps[1]["delay"], {"seconds": 60})

    def test_only_the_ai_plug_is_switched(self):
        for aid in ("ai_wake_plug_cycle", "ai_wake_plug_resume"):
            ents = entities(automation(aid)["actions"])
            switched = [e for e in ents if e.startswith("switch.")]
            self.assertTrue(switched)
            self.assertEqual(set(switched), {"switch.ai_socket"})
        self.assertNotIn("fastpi_plug", PKG.read_text())

    def test_cycle_start_is_recorded_before_the_cut(self):
        acts = automation("ai_wake_plug_cycle")["actions"]
        names = [s.get("action") for s in acts]
        self.assertLess(names.index("input_datetime.set_datetime"), names.index("switch.turn_off"))
        self.assertIn("ai_plug_cycle_started", pkg()["input_datetime"])

    def test_restart_inside_the_cut_switches_the_plug_back_on(self):
        a = automation("ai_wake_plug_resume")
        self.assertEqual(a["triggers"][0]["trigger"], "homeassistant")
        self.assertEqual(a["triggers"][0]["event"], "start")
        text = yaml.dump(a)
        self.assertIn("input_datetime.ai_plug_cycle_started", text)
        self.assertIn("600", text)
        self.assertEqual(entities(a["actions"]), ["switch.ai_socket"])

    def test_secret_in_example(self):
        ex = (CONFIG / "secrets.yaml.example").read_text()
        self.assertIn("ai_wake_cycle_webhook:", ex)
        self.assertIn("ai_power_push_token:", ex)

    def test_power_push_command_posts_watts_to_the_waker_with_the_token(self):
        c = pkg()["rest_command"]["ai_power_push"]
        self.assertEqual(c["method"], "post")
        self.assertTrue(c["url"].startswith("http://192.168.1.2:9003/power?w="))
        self.assertIn("{{ watts }}", c["url"])
        self.assertEqual(c["headers"]["X-Power-Token"], "!secret ai_power_push_token")

    def test_power_push_runs_on_change_every_minute_and_at_start_only_with_a_number(self):
        a = automation("ai_wake_power_push")
        trig = a["triggers"]
        self.assertIn({"trigger": "state", "entity_id": "sensor.ai_power"}, trig)
        self.assertIn({"trigger": "time_pattern", "minutes": "/1"}, trig)
        self.assertIn("homeassistant", [t["trigger"] for t in trig])
        self.assertIn("is_number", a["conditions"][0]["value_template"])
        act = a["actions"][0]
        self.assertEqual(act["action"], "rest_command.ai_power_push")
        self.assertIn("sensor.ai_power", act["data"]["watts"])


if __name__ == "__main__":
    unittest.main()
