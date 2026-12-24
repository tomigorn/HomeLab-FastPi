#!/usr/bin/env python3
"""live-check against a fake HA and a fake canary session.   python3 tests/test_live_check.py"""
import io
import json
import sys
import tempfile
import threading
import unittest
from contextlib import contextmanager, redirect_stdout, redirect_stderr
from http.server import BaseHTTPRequestHandler, HTTPServer
from importlib.machinery import SourceFileLoader
from pathlib import Path

LC = SourceFileLoader("live_check", str(Path(__file__).resolve().parent.parent / "scripts" / "live-check")).load_module()
TOKEN = "SESSIONTOKEN-abc123"  # leak-check: ok


class FakeHA(BaseHTTPRequestHandler):
    states = {}
    calls = []
    effect = {}

    def log_message(self, *a):
        pass

    def _send(self, code, body):
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(body).encode())

    def do_GET(self):
        if self.headers.get("Authorization") != f"Bearer {TOKEN}":
            return self._send(401, {})
        if self.path == "/api/":
            return self._send(200, {"message": "API running."})
        eid = self.path.rsplit("/", 1)[-1]
        self._send(200, {"entity_id": eid, "state": self.states[eid]})

    def do_POST(self):
        if self.headers.get("Authorization") != f"Bearer {TOKEN}":
            return self._send(401, {})
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])) or b"{}")
        _, _, domain, service = self.path.split("/")[1:5]
        FakeHA.calls.append((domain, service, data))
        if (domain, service) == ("automation", "trigger"):
            FakeHA.states.update(FakeHA.effect)
        elif service in ("turn_on", "turn_off"):
            FakeHA.states[data["entity_id"]] = service[5:]
        self._send(200, [])


def fake_session(log):
    @contextmanager
    def session():
        log.append("open")
        try:
            yield TOKEN
        finally:
            log.append("closed")
    return session


class Trigger(unittest.TestCase):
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
        self.log = []

    def run_lc(self, *args):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = LC.main(list(args), url=self.url, session=fake_session(self.log), timeout=1)
        return code, out.getvalue() + err.getvalue()

    def test_pass_and_restore(self):
        FakeHA.effect = {"switch.plug": "on"}
        code, out = self.run_lc("trigger", "automation.a", "switch.plug", "on")
        self.assertEqual(code, 0, out)
        self.assertIn("PASS", out)
        self.assertEqual(FakeHA.calls[0], ("automation", "trigger", {"entity_id": "automation.a", "skip_condition": True}))
        self.assertEqual(FakeHA.calls[-1], ("switch", "turn_off", {"entity_id": "switch.plug"}))
        self.assertEqual(self.log, ["open", "closed"])
        self.assertNotIn(TOKEN, out)

    def test_fail_when_state_never_reached(self):
        FakeHA.effect = {}
        code, out = self.run_lc("trigger", "automation.a", "switch.plug", "on")
        self.assertEqual(code, 1)
        self.assertIn("FAIL", out)
        self.assertEqual(self.log, ["open", "closed"])

    def test_already_in_expected_state_flips_first(self):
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

    def test_login_passes_when_session_opens(self):
        code, out = self.run_lc("login")
        self.assertEqual(code, 0, out)
        self.assertIn("PASS", out)
        self.assertEqual(self.log, ["open", "closed"])
        self.assertNotIn(TOKEN, out)

    def test_unknown_command_opens_no_session(self):
        code, _ = self.run_lc("reload")
        self.assertEqual(code, 2)
        self.assertEqual(self.log, [])


class CanarySession(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.lock = Path(self.dir.name) / "live-check.lock"
        self.ran = []

    def tearDown(self):
        self.dir.cleanup()

    def runner(self, canary_list="CANARY_GROUPS active=False groups=[]"):
        def run(cmd):
            self.ran.append(cmd[-2] + " homelab-users" if cmd[-1] == "homelab-users" else Path(cmd[-1]).name)
            return canary_list if "list" in cmd else ""
        return run

    def helper(self, script):
        return [sys.executable, "-c", script]

    def test_token_from_helper_then_cleanup(self):
        h = self.helper(f"import sys; print('TOKEN {TOKEN}', flush=True); sys.stdin.readline(); print('DELETED 2', flush=True)")
        with LC.canary_session(run=self.runner(), helper=h, lock=self.lock)() as tok:
            self.assertEqual(tok, TOKEN)
        self.assertEqual(self.ran[:2], ["add homelab-users", "canary-enable.sh"])
        self.assertEqual(self.ran[-3:], ["remove homelab-users", "canary-disable.sh", "list"])

    def test_strict_passes_flag_to_helper(self):
        h = self.helper(f"import os, sys; ok = os.environ.get('CANARY_STRICT_DIRECT') == '1'; print(('TOKEN {TOKEN}' if ok else 'NOFLAG'), flush=True); sys.stdin.readline(); print('DELETED 1', flush=True)")
        with LC.canary_session(run=self.runner(), helper=h, lock=self.lock, strict=True)() as tok:
            self.assertEqual(tok, TOKEN)

    def test_cleanup_when_check_raises(self):
        h = self.helper(f"import sys; print('TOKEN {TOKEN}', flush=True); sys.stdin.readline(); print('DELETED 1', flush=True)")
        with self.assertRaises(ValueError):
            with LC.canary_session(run=self.runner(), helper=h, lock=self.lock)():
                raise ValueError
        self.assertIn("canary-disable.sh", self.ran)

    def test_cleanup_when_login_fails(self):
        h = self.helper("import sys; print('LOGIN_FAIL stopped at ak-stage-password', file=sys.stderr); sys.exit(1)")
        with self.assertRaises(LC.SetupError) as e:
            with LC.canary_session(run=self.runner(), helper=h, lock=self.lock)():
                pass
        self.assertIn("LOGIN_FAIL", str(e.exception))
        self.assertEqual(self.ran[-3:], ["remove homelab-users", "canary-disable.sh", "list"])

    def test_session_left_in_ha_is_an_error_after_cleanup(self):
        h = self.helper(f"import sys; print('TOKEN {TOKEN}', flush=True); sys.stdin.readline(); print('NOT_DELETED 1', flush=True); print('current session delete: timeout', file=sys.stderr)")
        with self.assertRaises(LC.SetupError) as e:
            with LC.canary_session(run=self.runner(), helper=h, lock=self.lock)():
                pass
        self.assertIn("session not deleted", str(e.exception))
        self.assertEqual(self.ran[-3:], ["remove homelab-users", "canary-disable.sh", "list"])

    def test_missing_helper_is_a_setup_error_with_cleanup(self):
        with self.assertRaises(LC.SetupError):
            with LC.canary_session(run=self.runner(), helper=["/nonexistent/node"], lock=self.lock)():
                pass
        self.assertEqual(self.ran[-3:], ["remove homelab-users", "canary-disable.sh", "list"])

    def test_canary_not_at_rest_is_an_error(self):
        h = self.helper(f"import sys; print('TOKEN {TOKEN}', flush=True); sys.stdin.readline(); print('DELETED 1', flush=True)")
        with self.assertRaises(LC.SetupError) as e:
            with LC.canary_session(run=self.runner("CANARY_GROUPS active=True groups=['homelab-users']"), helper=h, lock=self.lock)():
                pass
        self.assertIn("not at rest", str(e.exception))

    def test_second_run_is_refused_while_locked(self):
        h = self.helper(f"import sys; print('TOKEN {TOKEN}', flush=True); sys.stdin.readline(); print('DELETED 1', flush=True)")
        with LC.canary_session(run=self.runner(), helper=h, lock=self.lock)():
            with self.assertRaises(LC.SetupError) as e:
                with LC.canary_session(run=self.runner(), helper=h, lock=self.lock)():
                    pass
        self.assertIn("another live-check", str(e.exception))


if __name__ == "__main__":
    unittest.main()
