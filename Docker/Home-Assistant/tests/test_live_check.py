#!/usr/bin/env python3
"""live-check against a fake HA.   python3 tests/test_live_check.py"""
import io
import json
import threading
import unittest
from contextlib import redirect_stdout, redirect_stderr
from http.server import BaseHTTPRequestHandler, HTTPServer
from importlib.machinery import SourceFileLoader
from pathlib import Path

LC = SourceFileLoader("live_check", str(Path(__file__).resolve().parent.parent / "scripts" / "live-check")).load_module()


class FakeHA(BaseHTTPRequestHandler):
    states = {}
    calls = []
    effect = {}
    admin_only = set()

    def log_message(self, *a):
        pass

    def _send(self, code, body):
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(body).encode())

    def do_GET(self):
        if self.headers.get("Authorization") != "Bearer tok":
            return self._send(401, {})
        if self.path == "/api/":
            return self._send(200, {"message": "API running."})
        eid = self.path.rsplit("/", 1)[-1]
        self._send(200, {"entity_id": eid, "state": self.states[eid]})

    def do_POST(self):
        if self.headers.get("Authorization") != "Bearer tok":
            return self._send(401, {})
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])) or b"{}")
        _, _, domain, service = self.path.split("/")[1:5]
        if (domain, service) in FakeHA.admin_only:
            return self._send(401, {})
        FakeHA.calls.append((domain, service, data))
        if (domain, service) == ("automation", "trigger"):
            FakeHA.states.update(FakeHA.effect)
        elif service in ("turn_on", "turn_off"):
            FakeHA.states[data["entity_id"]] = service[5:]
        self._send(200, [])


class LiveCheck(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.srv = HTTPServer(("127.0.0.1", 0), FakeHA)
        threading.Thread(target=cls.srv.serve_forever, daemon=True).start()
        cls.url = f"http://127.0.0.1:{cls.srv.server_port}"

    @classmethod
    def tearDownClass(cls):
        cls.srv.shutdown()

    def setUp(self):
        FakeHA.states = {"switch.plug": "off"}
        FakeHA.calls = []

    def run_lc(self, *args, token="tok"):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = LC.main(list(args), env={"HA_URL": self.url, "HA_TOKEN": token} if token else {"HA_URL": self.url}, timeout=1)  # leak-check: ok
        return code, out.getvalue() + err.getvalue()

    def test_pass_and_restore(self):
        FakeHA.effect = {"switch.plug": "on"}
        code, out = self.run_lc("trigger", "automation.a", "switch.plug", "on")
        self.assertEqual(code, 0, out)
        self.assertIn("PASS", out)
        self.assertEqual(FakeHA.calls[0], ("automation", "trigger", {"entity_id": "automation.a", "skip_condition": True}))
        self.assertEqual(FakeHA.calls[-1], ("switch", "turn_off", {"entity_id": "switch.plug"}))
        self.assertEqual(FakeHA.states["switch.plug"], "off")

    def test_fail_when_state_never_reached(self):
        FakeHA.effect = {}
        code, out = self.run_lc("trigger", "automation.a", "switch.plug", "on")
        self.assertEqual(code, 1)
        self.assertIn("FAIL", out)

    def test_already_in_expected_state_flips_first(self):
        FakeHA.states = {"switch.plug": "off"}
        FakeHA.effect = {"switch.plug": "off"}
        code, out = self.run_lc("trigger", "automation.a", "switch.plug", "off")
        self.assertEqual(code, 0, out)
        self.assertEqual(FakeHA.calls[0], ("switch", "turn_on", {"entity_id": "switch.plug"}))
        self.assertEqual(FakeHA.calls[1][:2], ("automation", "trigger"))
        self.assertEqual(FakeHA.states["switch.plug"], "off")

    def test_already_in_expected_non_switchable_is_refused(self):
        FakeHA.states = {"switch.plug": "heat"}
        code, out = self.run_lc("trigger", "automation.a", "switch.plug", "heat")
        self.assertEqual(code, 2)
        self.assertEqual(FakeHA.calls, [])

    def test_missing_token(self):
        code, out = self.run_lc("trigger", "automation.a", "switch.plug", "on", token=None)
        self.assertEqual(code, 2)
        self.assertIn("HA_TOKEN", out)

    def test_reload(self):
        code, _ = self.run_lc("reload")
        self.assertEqual(code, 0)
        self.assertEqual(FakeHA.calls, [("automation", "reload", {})])

    def test_reload_refused_for_non_admin(self):
        FakeHA.admin_only = {("automation", "reload")}
        try:
            code, out = self.run_lc("reload")
        finally:
            FakeHA.admin_only = set()
        self.assertEqual(code, 2)
        self.assertIn("not an HA admin", out)
        self.assertNotIn("revoked", out)

    def test_wrong_token(self):
        code, out = self.run_lc("reload", token="bad")
        self.assertEqual(code, 2)
        self.assertIn("revoked", out)


if __name__ == "__main__":
    unittest.main()
