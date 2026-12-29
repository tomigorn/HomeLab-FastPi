#!/usr/bin/env python3
"""Black-box tests for AI-Server-Waker: real HTTP against the running binary, fakes for ai-server, the WoL broadcast, Alertmanager and Home Assistant.

Runs inside a network-less container (run.sh), everything on loopback:
  127.0.0.1:9003  the waker (SUT); the test client is the trusted proxy (127.0.0.1)
  127.0.0.2       ai-server (sshd on 22; its TLS proxy: Open WebUI on 3443, llama router on 8443, client certificate required)
  127.0.0.3:9     WoL sink (TARGET_BROADCAST)
  127.0.0.4:9093  Alertmanager (wake failure alerts)
  127.0.0.5:8123  Home Assistant (plug power-cycle webhook)
  127.0.0.9       an untrusted client
SUT is the command line, e.g. "/sut/ai-server-waker". CERTS: test CA, server cert (ai-server.lan) and client certs from run.sh.
"""
import http.client
import http.server
import json
import os
import re
import shlex
import socket
import socketserver
import ssl
import subprocess
import threading
import time
import unittest

SUT = os.environ.get("SUT", "/sut/ai-server-waker")
MAC = "02:00:5e:40:50:61"
MAGIC = b"\xff" * 6 + bytes.fromhex(MAC.replace(":", "")) * 16
AI = "127.0.0.2"
PORT = 9003
KEY = "not-a-real-key"
HOOK = "ai-cycle-test-hook"
PTOKEN = "power-test-token"
TMP = os.environ.get("TMPDIR", "/tmp")
KEY_FILE = os.path.join(TMP, "llama-key")
PTOKEN_FILE = os.path.join(TMP, "ai-power-token")
METRICS = os.path.join(TMP, "ai_wake.prom")
CERTS = os.environ.get("CERTS", "/certs")

BASE_ENV = {
    "WAKER_LISTEN_PORT": str(PORT), "WAKER_BIND": "127.0.0.1", "TARGET_MAC": MAC,
    "TARGET_BROADCAST": "127.0.0.3", "TARGET_HOST": AI, "WEBUI_PORT": "3443", "LLAMA_PORT": "8443",
    "AI_TLS_CA": CERTS + "/ca.crt", "AI_TLS_CERT": CERTS + "/waker.crt", "AI_TLS_KEY": CERTS + "/waker.key", "AI_TLS_NAME": "ai-server.lan",
    "LLAMA_KEY_FILE": KEY_FILE, "TRUSTED_PROXY": "127.0.0.1",
    "WAKE_COUNTDOWN": "240", "WAKE_PROBE_INTERVAL": "1", "WAKE_RETRY_INTERVAL": "1",
    "PLUG_CYCLE_AFTER": "2", "WAKE_GIVEUP": "8", "WAKE_RECOVERY_POLL": "1",
    "HA_URL": "http://127.0.0.5:8123", "HA_WEBHOOK_ID": HOOK, "AI_POWER_TOKEN_FILE": PTOKEN_FILE,
    "ALERTMANAGER_URL": "http://127.0.0.4:9093", "WAKE_METRICS": METRICS,
    "WAKER_VERSION_FILE": "/nonexistent", "PATH": "/usr/local/bin:/usr/bin:/bin", "TZ": "UTC",
}

NAV = {"X-Authentik-Username": "alice", "Sec-Fetch-Mode": "navigate", "Accept": "text/html,application/xhtml+xml", "X-Forwarded-Uri": "/"}
XHR = {"X-Authentik-Username": "alice", "Sec-Fetch-Mode": "cors", "Accept": "*/*", "X-Forwarded-Uri": "/_app/version.json"}
JARGON = ("magic packet", "ai-server", "192.168.", "Wake-on-LAN", "llama", "ssh")


def wait_for(cond, timeout, step=0.05):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        if cond():
            return True
        time.sleep(step)
    return cond()


class TcpPort:
    def __init__(self, host, port):
        self.addr = (host, port)
        self.sock = None

    def start(self):
        if self.sock:
            return
        s = socket.socket()
        s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        s.bind(self.addr)
        s.listen(64)
        self.sock = s
        threading.Thread(target=self._loop, args=(s,), daemon=True).start()

    def _loop(self, s):
        while True:
            try:
                c, _ = s.accept()
                c.close()
            except OSError:
                return

    def stop(self):
        if self.sock:
            try:
                self.sock.shutdown(socket.SHUT_RDWR)
            except OSError:
                pass
            self.sock.close()
            self.sock = None


class FastServer(http.server.ThreadingHTTPServer):
    """No socket.getfqdn() in server_bind: without a network it waits seconds for DNS."""
    allow_reuse_address = True
    daemon_threads = True

    def server_bind(self):
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address[:2]


class HttpFake:
    """Small HTTP server that can be started and stopped; handler(fake, method, path, headers, body) -> (status, body)."""

    def __init__(self, host, port, handler, tls=None):
        self.addr = (host, port)
        self.handler = handler
        self.tls = tls
        self.srv = None
        self.requests = []
        self.lock = threading.Lock()

    def start(self):
        if self.srv:
            return
        fake = self

        class H(http.server.BaseHTTPRequestHandler):
            def _do(self):
                body = self.rfile.read(int(self.headers.get("Content-Length", 0) or 0))
                with fake.lock:
                    fake.requests.append((self.command, self.path, {k.lower(): v for k, v in self.headers.items()}, body))
                status, out = fake.handler(fake, self.command, self.path, self.headers, body)
                out = out.encode() if isinstance(out, str) else out
                self.send_response(status)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(out)))
                self.end_headers()
                self.wfile.write(out)

            do_GET = do_POST = _do

            def log_message(self, *a):
                pass

        self.srv = FastServer(self.addr, H)
        if self.tls:
            self.srv.socket = self.tls.wrap_socket(self.srv.socket, server_side=True)
        threading.Thread(target=self.srv.serve_forever, daemon=True).start()

    def stop(self):
        if self.srv:
            self.srv.shutdown()
            self.srv.server_close()
            self.srv = None

    def paths(self):
        with self.lock:
            return [r[1] for r in self.requests]

    def reset(self):
        with self.lock:
            self.requests = []


def ai_tls(server="server"):
    """ai-server's TLS proxy: TLS 1.3, client certificate of the test CA required."""
    ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    ctx.load_cert_chain(f"{CERTS}/{server}.crt", f"{CERTS}/{server}.key")
    ctx.verify_mode = ssl.CERT_REQUIRED
    ctx.load_verify_locations(f"{CERTS}/ca.crt")
    return ctx


def webui_handler(fake, method, path, headers, body):
    return (200, '{"status":true}') if path == "/health" else (404, "{}")


class Llama:
    def __init__(self):
        self.status = "loaded"
        self.fake = HttpFake(AI, 8443, self.handle, ai_tls())

    def handle(self, fake, method, path, headers, body):
        if headers.get("Authorization") != "Bearer " + KEY:
            return 401, '{"error":"Invalid API Key"}'
        if path != "/v1/models":
            return 404, "{}"
        return 200, json.dumps({"data": [
            {"id": "main", "object": "model", "status": {"value": self.status, "args": ["--port", "1"]}},
            {"id": "other", "object": "model", "status": {"value": "unloaded"}},
        ]})


class WolSink:
    def __init__(self):
        self.packets = []
        self.lock = threading.Lock()
        s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        s.bind(("127.0.0.3", 9))
        self.sock = s
        threading.Thread(target=self._loop, daemon=True).start()

    def _loop(self):
        while True:
            data, _ = self.sock.recvfrom(2048)
            with self.lock:
                self.packets.append(data)

    def count(self):
        with self.lock:
            return len(self.packets)

    def reset(self):
        with self.lock:
            self.packets = []


def am_handler(fake, method, path, headers, body):
    return 200, ""


class Sut:
    def __init__(self, env):
        self.env = dict(BASE_ENV, **env)
        self.lines = []
        self.lock = threading.Lock()
        self.proc = None

    def start(self):
        self.proc = subprocess.Popen(shlex.split(SUT), env=self.env, stdout=subprocess.PIPE,
                                     stderr=subprocess.STDOUT, text=True, errors="replace")
        threading.Thread(target=self._read, daemon=True).start()
        if not wait_for(self._listening, 10):
            self.stop()
            raise RuntimeError("SUT did not start:\n" + self.log())

    def _listening(self):
        try:
            socket.create_connection(("127.0.0.1", PORT), timeout=0.2).close()
            return True
        except OSError:
            return False

    def _read(self):
        try:
            for line in self.proc.stdout:
                with self.lock:
                    self.lines.append(line.rstrip("\n"))
        except ValueError:
            pass

    def log(self):
        with self.lock:
            return "\n".join(self.lines)

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait()
        if self.proc:
            self.proc.stdout.close()
        wait_for(lambda: not self._listening(), 3)


def request(method, path, headers=None, source="127.0.0.1"):
    c = http.client.HTTPConnection("127.0.0.1", PORT, timeout=10, source_address=(source, 0))
    c.request(method, path, headers=headers or {})
    r = c.getresponse()
    body = r.read().decode("utf-8", "replace")
    c.close()
    return r.status, {k.lower(): v for k, v in r.getheaders()}, body


def status():
    return json.loads(request("GET", "/status")[2])


WOL = WolSink()
ALERTS = HttpFake("127.0.0.4", 9093, am_handler)
ALERTS.start()
HA = HttpFake("127.0.0.5", 8123, am_handler)
HA.start()


class Base(unittest.TestCase):
    ENV = {}

    def setUp(self):
        with open(KEY_FILE, "w") as f:
            f.write(KEY + "\n")
        with open(PTOKEN_FILE, "w") as f:
            f.write(PTOKEN + "\n")
        self.ssh = TcpPort(AI, 22)
        self.webui = HttpFake(AI, 3443, webui_handler, ai_tls())
        self.llama = Llama()
        WOL.reset()
        ALERTS.reset()
        HA.reset()
        self.sut = Sut(self.ENV)
        self.sut.start()

    def tearDown(self):
        self.sut.stop()
        self.ssh.stop()
        self.webui.stop()
        self.llama.fake.stop()

    def up(self, model="loaded"):
        self.llama.status = model
        self.ssh.start()
        self.webui.start()
        self.llama.fake.start()

    def alerts(self):
        with ALERTS.lock:
            return [json.loads(r[3])[0] for r in ALERTS.requests]

    def alert_names(self):
        return [a["labels"]["alertname"] for a in self.alerts()]

    def hooks(self):
        return [p for p in HA.paths()]

    def push_power(self, watts, token=PTOKEN, source="127.0.0.1", method="POST"):
        h = {"X-Power-Token": token} if token is not None else {}
        return request(method, "/power?w=" + str(watts), h, source=source)[0]


class Basics(Base):
    def test_healthz(self):
        s, _, b = request("GET", "/healthz")
        self.assertEqual((s, b.strip()), (200, "ok"))

    def test_unknown_path_404(self):
        self.assertEqual(request("GET", "/nope")[0], 404)

    def test_health_flag(self):
        r = subprocess.run(shlex.split(SUT) + ["--health"], env=self.sut.env, timeout=10)
        self.assertEqual(r.returncode, 0)

    def test_metrics_written_at_start(self):
        self.assertTrue(wait_for(lambda: os.path.exists(METRICS), 3))
        t = open(METRICS).read()
        self.assertIn('ai_wake_phase{phase="idle"} 1', t)
        self.assertIn('ai_wake_phase{phase="power_cycle"} 0', t)
        self.assertIn("ai_wake_power_cycles_total 0", t)


class Gate(Base):
    def test_awake_passes_without_wake(self):
        self.up()
        s, _, _ = request("GET", "/gate", NAV)
        self.assertEqual(s, 200)
        time.sleep(0.3)
        self.assertEqual(WOL.count(), 0)

    def test_awake_xhr_passes(self):
        self.up()
        self.assertEqual(request("GET", "/gate", XHR)[0], 200)

    def test_awake_model_not_needed_for_pass_through(self):
        self.up(model="unloaded")
        self.assertEqual(request("GET", "/gate", NAV)[0], 200)

    def test_logged_out_never_wakes(self):
        h = dict(NAV)
        del h["X-Authentik-Username"]
        s, _, b = request("GET", "/gate", h)
        self.assertEqual(s, 503)
        self.assertIn("asleep", b)
        time.sleep(1.5)
        self.assertEqual(WOL.count(), 0)
        self.assertIsNone(status()["waited_seconds"])

    def test_untrusted_peer_never_wakes(self):
        s, _, _ = request("GET", "/gate", NAV, source="127.0.0.9")
        self.assertEqual(s, 503)
        time.sleep(1.5)
        self.assertEqual(WOL.count(), 0)

    def test_background_request_never_wakes(self):
        s, _, _ = request("GET", "/gate", XHR)
        self.assertEqual(s, 503)
        time.sleep(1.5)
        self.assertEqual(WOL.count(), 0)

    def test_signed_in_navigation_wakes_and_shows_stages(self):
        s, h, b = request("GET", "/gate", NAV)
        self.assertEqual(s, 503)
        self.assertEqual(h.get("retry-after"), "5")
        self.assertTrue(wait_for(lambda: WOL.count() >= 1, 2))
        with WOL.lock:
            self.assertEqual(WOL.packets[0], MAGIC)
        for stage in ("Power on", "Server reachable", "Chat app", "Model loaded"):
            self.assertIn(stage, b)
        self.assertIn("Usually ready after about 4 min", b)
        self.assertIn('http-equiv="refresh" content="5"', b)
        for j in JARGON:
            self.assertNotIn(j, b)
        self.assertIsNotNone(status()["waited_seconds"])

    def test_wol_resent_while_down(self):
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: WOL.count() >= 3, 4))

    def test_second_request_joins_the_wake(self):
        request("GET", "/gate", NAV)
        time.sleep(1.2)
        request("GET", "/gate", NAV)
        st = status()
        self.assertGreaterEqual(st["waited_seconds"], 1)
        self.assertEqual(self.sut.log().count("sent WoL"), 1)


class Wake(Base):
    ENV = {"PLUG_CYCLE_AFTER": "15", "WAKE_GIVEUP": "20"}

    def test_stages_then_ready(self):
        request("GET", "/gate", NAV)
        self.assertEqual(status()["phase"], "waking")
        self.ssh.start()
        self.assertTrue(wait_for(lambda: status()["stage"]["ssh"], 3))
        self.webui.start()
        self.llama.status = "loading"
        self.llama.fake.start()
        self.assertTrue(wait_for(lambda: status()["stage"]["model"] == "loading", 3))
        s, _, b = request("GET", "/gate", NAV)
        self.assertEqual(s, 503)
        self.assertIn("Loading the model", b)
        self.llama.status = "loaded"
        self.assertTrue(wait_for(lambda: status()["phase"] == "idle", 3))
        self.assertEqual(request("GET", "/gate", NAV)[0], 200)
        st = status()
        self.assertTrue(st["up"])
        self.assertIsNone(st["waited_seconds"])
        self.assertEqual(self.hooks(), [])
        self.assertEqual(self.alert_names(), [])

    def test_model_probe_sends_key_and_key_is_never_logged(self):
        request("GET", "/gate", NAV)
        self.up(model="loaded")
        self.assertTrue(wait_for(lambda: status()["phase"] == "idle", 3))
        with self.llama.fake.lock:
            auth = [r[2].get("authorization") for r in self.llama.fake.requests]
        self.assertIn("Bearer " + KEY, auth)
        self.assertNotIn(KEY, self.sut.log())

    def test_no_wol_once_ssh_answers(self):
        request("GET", "/gate", NAV)
        self.ssh.start()
        self.assertTrue(wait_for(lambda: status()["stage"]["ssh"], 3))
        n = WOL.count()
        time.sleep(2.2)
        self.assertEqual(WOL.count(), n)


class PlugCycle(Base):
    def test_no_ssh_cycles_plug_once_then_fails(self):
        self.assertEqual(self.push_power(7.1), 200)
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: self.hooks(), 5))
        self.assertEqual(self.hooks(), ["/api/webhook/" + HOOK])
        with HA.lock:
            self.assertEqual(HA.requests[0][0], "POST")
        self.assertTrue(wait_for(lambda: status()["phase"] == "power_cycle", 1))
        s, _, b = request("GET", "/gate", NAV)
        self.assertIn("Restarting the power", b)
        self.assertNotIn(HOOK, self.sut.log())
        # gives up WAKE_GIVEUP=8 s after the wake, the plug cycle is at ~2 s: 6 s left left no margin and failed under load (rebuild 2026-12-29)
        self.assertTrue(wait_for(lambda: "AiServerWakeFailed" in self.alert_names(), 12))
        self.assertEqual(len(self.hooks()), 1)
        a = self.alerts()[0]
        self.assertEqual(a["labels"]["reason"], "no_boot")
        self.assertEqual(a["labels"]["host"], "ai-server")
        self.assertEqual(status()["phase"], "broken")
        t = open(METRICS).read()
        self.assertIn("ai_wake_power_cycles_total 1", t)
        self.assertIn('ai_wake_failures_total{reason="no_boot"} 1', t)

    def test_broken_page_and_retry_without_second_cycle(self):
        self.push_power(7.1)
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: status()["phase"] == "broken", 12))
        n = WOL.count()
        s, _, b = request("GET", "/gate", NAV)
        self.assertEqual(s, 503)
        self.assertIn("did not start", b)
        self.assertIn("ai-wake-retry=1", b)
        time.sleep(1.2)
        self.assertEqual(WOL.count(), n)
        retry = dict(NAV, **{"X-Forwarded-Uri": "/?ai-wake-retry=1"})
        request("GET", "/gate", retry)
        self.assertTrue(wait_for(lambda: WOL.count() > n, 2))
        self.assertEqual(status()["phase"], "waking")
        time.sleep(4)
        self.assertEqual(len(self.hooks()), 1)

    def test_recovery_after_failure(self):
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: status()["phase"] == "broken", 12))
        self.up()
        self.assertTrue(wait_for(lambda: "AiServerWakeRecovered" in self.alert_names(), 4))
        self.assertEqual(status()["phase"], "idle")
        self.assertEqual(request("GET", "/gate", NAV)[0], 200)

    def test_ssh_up_service_down_no_cycle(self):
        self.ssh.start()
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: "AiServerWakeFailed" in self.alert_names(), 12))
        self.assertEqual(self.hooks(), [])
        self.assertEqual(self.alerts()[0]["labels"]["reason"], "service_down")

    def test_model_never_loads(self):
        self.up(model="unloaded")
        self.webui.stop()
        request("GET", "/gate", NAV)
        self.webui.start()
        self.assertTrue(wait_for(lambda: "AiServerWakeFailed" in self.alert_names(), 12))
        self.assertEqual(self.alerts()[0]["labels"]["reason"], "model_not_loaded")
        self.assertEqual(self.hooks(), [])
        self.assertEqual(request("GET", "/gate", NAV)[0], 200)

    def test_recovered_after_cycle(self):
        self.push_power(7.1)
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: self.hooks(), 5))
        self.up()
        self.assertTrue(wait_for(lambda: "AiServerWakeRecovered" in self.alert_names(), 4))
        self.assertNotIn("AiServerWakeFailed", self.alert_names(), self.sut.log())


class PowerGuard(Base):
    ENV = {"POWER_FRESH": "3"}

    def failed_reason(self):
        self.assertTrue(wait_for(lambda: "AiServerWakeFailed" in self.alert_names(), 12), self.sut.log())
        return self.alerts()[0]["labels"]["reason"]

    def test_box_on_no_cut_and_failed_with_reason(self):
        self.assertEqual(self.push_power(88.5), 200)
        request("GET", "/gate", NAV)
        self.assertEqual(self.failed_reason(), "box_on")
        self.assertEqual(self.hooks(), [])
        self.assertIn("box is on (88.5 W), no power cut", self.sut.log())
        self.assertIn('ai_wake_failures_total{reason="box_on"} 1', open(METRICS).read())
        self.assertIn("ai_wake_power_cycles_total 0", open(METRICS).read())

    def test_just_above_threshold_no_cut(self):
        self.push_power(20.1)
        request("GET", "/gate", NAV)
        self.assertEqual(self.failed_reason(), "box_on")
        self.assertEqual(self.hooks(), [])

    def test_at_threshold_cuts(self):
        self.push_power(20)
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: self.hooks(), 5))

    def test_no_reading_no_cut(self):
        request("GET", "/gate", NAV)
        self.assertEqual(self.failed_reason(), "no_power_reading")
        self.assertEqual(self.hooks(), [])
        self.assertIn("no fresh power reading, no power cut", self.sut.log())

    def test_stale_reading_no_cut(self):
        self.push_power(7.1)
        time.sleep(3.5)
        request("GET", "/gate", NAV)
        self.assertEqual(self.failed_reason(), "no_power_reading")
        self.assertEqual(self.hooks(), [])

    def test_latest_reading_counts(self):
        self.push_power(90)
        self.push_power(7.0)
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: self.hooks(), 5))

    def test_box_on_recovers_when_it_finishes_booting(self):
        self.push_power(90)
        request("GET", "/gate", NAV)
        time.sleep(3)
        self.up()
        self.assertTrue(wait_for(lambda: status()["phase"] == "idle", 6))
        self.assertEqual(self.hooks(), [])
        self.assertNotIn("AiServerWakeFailed", self.alert_names())


class PowerPush(Base):
    def test_wrong_or_missing_token_rejected(self):
        self.assertEqual(self.push_power(7, token="nope"), 403)
        self.assertEqual(self.push_power(7, token=None), 403)

    def test_other_source_rejected(self):
        self.assertEqual(self.push_power(7, source="127.0.0.9"), 403)

    def test_post_only(self):
        self.assertEqual(self.push_power(7, method="GET"), 405)

    def test_bad_values_rejected(self):
        for w in ("abc", "", "-1", "nan", "inf", "100000"):
            self.assertEqual(self.push_power(w), 400, w)

    def test_token_never_logged_and_no_phase_change(self):
        self.push_power(7.1)
        self.assertNotIn(PTOKEN, self.sut.log())
        self.assertEqual(status()["phase"], "idle")


class NoPowerToken(Base):
    ENV = {"AI_POWER_TOKEN_FILE": "/nonexistent"}

    def test_push_disabled_and_no_cut(self):
        self.assertEqual(self.push_power(7, token=""), 403)
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: "AiServerWakeFailed" in self.alert_names(), 12))
        self.assertEqual(self.hooks(), [])
        self.assertIn("no power-push token", self.sut.log())


class NoHook(Base):
    ENV = {"HA_WEBHOOK_ID": ""}

    def test_without_webhook_no_cycle(self):
        request("GET", "/gate", NAV)
        self.assertTrue(wait_for(lambda: status()["phase"] == "broken", 12))
        self.assertEqual(self.hooks(), [])
        self.assertIn("no plug webhook", self.sut.log())


class NoKey(Base):
    def setUp(self):
        super().setUp()
        os.remove(KEY_FILE)
        self.sut.stop()
        self.sut = Sut({})
        self.sut.start()

    def test_ready_on_webui_without_key(self):
        request("GET", "/gate", NAV)
        self.ssh.start()
        self.webui.start()
        self.assertTrue(wait_for(lambda: status()["phase"] == "idle", 3))
        self.assertEqual(status()["stage"]["model"], "unknown")


class Manual(Base):
    def test_wake_needs_post_and_header(self):
        self.assertEqual(request("GET", "/wake")[0], 405)
        self.assertEqual(request("POST", "/wake")[0], 403)
        self.assertEqual(request("POST", "/wake", {"X-Wake": "1", "Origin": "https://evil.example", "Host": "127.0.0.1:9003"})[0], 403)
        time.sleep(0.3)
        self.assertEqual(WOL.count(), 0)
        s, _, b = request("POST", "/wake", {"X-Wake": "1"})
        self.assertEqual((s, json.loads(b)), (200, {"sent": True}))
        self.assertTrue(wait_for(lambda: WOL.count() >= 1, 2))
        self.assertEqual(status()["phase"], "waking")

    def test_page(self):
        s, _, b = request("GET", "/")
        self.assertEqual(s, 200)
        self.assertIn("AI chat", b)
        self.assertIn("/status", b)

    def test_status_shape(self):
        self.up()
        st = status()
        self.assertEqual(set(st), {"up", "phase", "stage", "waited_seconds", "power_cycled"})
        self.assertEqual(st["stage"], {"ssh": True, "webui": True, "model": "loaded"})
        self.assertTrue(st["up"])


class Tls(Base):
    def test_foreign_server_cert_is_not_trusted(self):
        self.ssh.start()
        self.webui = HttpFake(AI, 3443, webui_handler, ai_tls("foreign"))
        self.webui.start()
        time.sleep(0.5)
        st = status()
        self.assertFalse(st["stage"]["webui"])
        self.assertFalse(st["up"])
        self.assertEqual(self.webui.paths(), [])

    def test_probes_use_tls_with_client_cert(self):
        self.up()
        self.assertTrue(wait_for(lambda: status()["up"], 3))
        self.assertIn("/health", self.webui.paths())
        self.assertIn("/v1/models", self.llama.fake.paths())

    def test_missing_cert_fails_at_start(self):
        env = dict(BASE_ENV, AI_TLS_KEY="/nonexistent")
        r = subprocess.run(shlex.split(SUT), env=env, capture_output=True, text=True, timeout=10)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("AI_TLS", r.stdout + r.stderr)


if __name__ == "__main__":
    unittest.main()
