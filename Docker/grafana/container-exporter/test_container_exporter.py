#!/usr/bin/env python3
"""Tests for the pure parts of container_exporter.py.   python3 test_container_exporter.py"""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import container_exporter as ex  # noqa: E402

NOW = ex.parse_ts("2026-10-20T03:00:00Z")


def c(name, status="running", policy="unless-stopped", health=None, restarts=0,
      started="2026-10-20T02:00:00.123456789Z", project="infra__traefik", cid=None):
    state = {"Status": status, "Running": status == "running", "StartedAt": started}
    if health:
        state["Health"] = {"Status": health}
    return {"Id": cid or name * 4, "Name": "/" + name, "RestartCount": restarts, "State": state,
            "HostConfig": {"RestartPolicy": {"Name": policy}},
            "Config": {"Labels": {"com.docker.compose.project": project} if project else {}}}


class Rows(unittest.TestCase):
    def test_expected_follows_restart_policy_and_manual_stop(self):
        rows = {r["name"]: r for r in ex.rows([
            c("traefik"), c("cloudflared", policy="always"), c("crashed", status="exited"),
            c("stopped", status="exited", cid="s1"), c("oneshot", status="exited", policy="no"),
            c("failing", status="exited", policy="on-failure")], manually_stopped={"s1"})}
        self.assertEqual({n: r["expected"] for n, r in rows.items()},
                         {"traefik": 1, "cloudflared": 1, "crashed": 1, "stopped": 0, "oneshot": 0, "failing": 0})
        self.assertEqual(rows["crashed"]["running"], 0)
        self.assertEqual(rows["traefik"]["running"], 1)

    def test_running_but_flagged_unless_stopped_is_restart_blocked(self):
        # a reload signal sent with docker kill sets HasBeenManuallyStopped on a running container; dockerd then skips it at boot
        rows = {r["name"]: r for r in ex.rows([
            c("crowdsec", cid="f1"), c("traefik"), c("cloudflared", policy="always", cid="f2"),
            c("parked", status="exited", cid="f3"), c("job", policy="no", cid="f4")], manually_stopped={"f1", "f2", "f3", "f4"})}
        self.assertEqual({n: r["blocked"] for n, r in rows.items()},
                         {"crowdsec": 1, "traefik": 0, "cloudflared": None, "parked": None, "job": None})
        self.assertEqual((rows["crowdsec"]["expected"], rows["parked"]["expected"]), (1, 0))

    def test_flag_is_read_for_running_and_stopped_containers(self):
        import tempfile, json
        root = tempfile.mkdtemp()
        for cid, flag in (("run1", True), ("run2", False), ("off1", True)):
            os.makedirs(os.path.join(root, "containers", cid))
            json.dump({"HasBeenManuallyStopped": flag}, open(os.path.join(root, "containers", cid, "config.v2.json"), "w"))
        old, ex.DOCKER_ROOT = ex.DOCKER_ROOT, root
        try:
            got = ex.manually_stopped([c("a", cid="run1"), c("b", cid="run2"), c("d", status="exited", cid="off1"), c("e", cid="gone")])
        finally:
            ex.DOCKER_ROOT = old
        self.assertEqual(got, {"run1", "off1"})

    def test_compose_run_one_offs_are_left_out(self):
        run = c("clamav-hostscan-run-1a2b3c", health="unhealthy", restarts=5, project="clamav")
        run["Config"]["Labels"]["com.docker.compose.oneoff"] = "True"
        svc = c("clamav", health="healthy", project="clamav")
        svc["Config"]["Labels"]["com.docker.compose.oneoff"] = "False"
        self.assertEqual([r["name"] for r in ex.rows([run, svc], set())], ["clamav"])

    def test_created_and_restarting_are_not_running(self):
        rows = {r["name"]: r for r in ex.rows([c("a", status="created"), c("b", status="restarting")], set())}
        self.assertEqual((rows["a"]["running"], rows["b"]["running"]), (0, 0))
        self.assertEqual((rows["a"]["expected"], rows["b"]["expected"]), (1, 1))

    def test_health_restarts_started_project(self):
        r = ex.rows([c("x", health="unhealthy", restarts=53, project=None)], set())[0]
        self.assertEqual((r["unhealthy"], r["restarts"], r["project"]), (1, 53, ""))
        self.assertEqual(r["started"], ex.parse_ts("2026-10-20T02:00:00Z"))
        self.assertIsNone(ex.rows([c("y")], set())[0]["unhealthy"])
        self.assertEqual(ex.rows([c("z", health="healthy")], set())[0]["unhealthy"], 0)

    def test_stopped_container_keeps_no_stale_health(self):
        self.assertIsNone(ex.rows([c("v", status="exited", policy="no", health="unhealthy")], set())[0]["unhealthy"])

    def test_never_started_has_no_start_time(self):
        self.assertIsNone(ex.rows([c("n", status="created", started="0001-01-01T00:00:00Z")], set())[0]["started"])


class CgroupMemory(unittest.TestCase):
    def setUp(self):
        import tempfile
        self.root = tempfile.mkdtemp()
        scope = os.path.join(self.root, "system.slice", "docker-abc.scope")
        os.makedirs(scope)
        for f, v in (("memory.swap.current", "90669056\n"), ("memory.peak", "806748160\n"),
                     ("memory.stat", "anon 395935744\npgfault 6690477\npgmajfault 114897\n")):
            open(os.path.join(scope, f), "w").write(v)

    def test_reads_swap_and_peak_of_a_running_container(self):
        self.assertEqual(ex.cgroup_memory("abc", self.root), {"swap": 90669056, "peak": 806748160, "majfault": 114897})

    def test_missing_scope_gives_none(self):
        self.assertEqual(ex.cgroup_memory("gone", self.root), {"swap": None, "peak": None, "majfault": None})

    def test_rows_carry_swap_and_peak_only_while_running(self):
        rs = {r["name"]: r for r in ex.rows([c("vl", cid="abc"), c("off", status="exited", cid="abc")], set(),
                                            mem=lambda cid: ex.cgroup_memory(cid, self.root))}
        self.assertEqual((rs["vl"]["swap"], rs["vl"]["peak"]), (90669056, 806748160))
        self.assertEqual((rs["off"]["swap"], rs["off"]["peak"], rs["off"]["majfault"]), (None, None, None))
        out = ex.render(list(rs.values()), None)
        self.assertIn('container_memory_swap_bytes{name="vl",project="infra__traefik"} 90669056', out)
        self.assertIn('container_memory_peak_bytes{name="vl",project="infra__traefik"} 806748160', out)
        self.assertIn('# TYPE container_memory_major_faults_total counter', out)
        self.assertIn('container_memory_major_faults_total{name="vl",project="infra__traefik"} 114897', out)
        self.assertNotIn('container_memory_swap_bytes{name="off"', out)
        self.assertNotIn('container_memory_major_faults_total{name="off"', out)


class Render(unittest.TestCase):
    def test_metrics(self):
        out = ex.render(ex.rows([c("traefik", health="healthy", restarts=2), c("vault", status="exited", policy="no", project="")], set()),
                        unclean=1)
        self.assertIn('container_expected_running{name="traefik",project="infra__traefik"} 1', out)
        self.assertIn('container_running{name="vault",project=""} 0', out)
        self.assertIn('container_restart_count{name="traefik",project="infra__traefik"} 2', out)
        self.assertIn('container_unhealthy{name="traefik",project="infra__traefik"} 0', out)
        self.assertNotIn('container_unhealthy{name="vault"', out)
        self.assertIn('container_started_timestamp_seconds{name="traefik",project="infra__traefik"} 1792461600', out)
        self.assertIn("host_last_boot_unclean 1", out)
        self.assertIn('container_restart_blocked{name="traefik",project="infra__traefik"} 0', out)
        self.assertNotIn('container_restart_blocked{name="vault"', out)
        self.assertEqual(out.count("# TYPE container_running gauge"), 1)


class Unclean(unittest.TestCase):
    def test_journald_replaced_a_dirty_journal(self):
        self.assertTrue(ex.boot_was_unclean(
            "systemd-journald[345]: File /var/log/journal/x/system.journal corrupted or uncleanly shut down, renaming and replacing."))
        self.assertFalse(ex.boot_was_unclean("systemd-journald[345]: Journal started"))


class Watchdog(unittest.TestCase):
    """Prometheus or Alertmanager down: nothing else can alert, so the exporter tells Telegram itself."""

    def test_quiet_until_down_for_ten_minutes_then_once(self):
        s = {}
        self.assertIsNone(ex.watchdog(s, NOW, {"prometheus": False, "alertmanager": True}))
        self.assertIsNone(ex.watchdog(s, NOW + 540, {"prometheus": False, "alertmanager": True}))
        msg = ex.watchdog(s, NOW + 600, {"prometheus": False, "alertmanager": True})
        self.assertTrue(msg.startswith("🔴 <b>MonitoringDown</b>\n\n"))
        self.assertIn("• prometheus (since", msg)
        self.assertIn("<blockquote expandable>", msg)
        self.assertIsNone(ex.watchdog(s, NOW + 660, {"prometheus": False, "alertmanager": True}))
        back = ex.watchdog(s, NOW + 900, {"prometheus": True, "alertmanager": True})
        self.assertTrue(back.startswith("✅ <b>MonitoringDown</b> · resolved\n\n"))
        self.assertIn("• prometheus", back)
        self.assertIsNone(ex.watchdog(s, NOW + 960, {"prometheus": True, "alertmanager": True}))

    def test_short_blip_sends_nothing(self):
        s = {}
        ex.watchdog(s, NOW, {"prometheus": False, "alertmanager": False})
        self.assertIsNone(ex.watchdog(s, NOW + 120, {"prometheus": True, "alertmanager": True}))
        self.assertEqual(s, {"down_since": {}, "notified": []})

    def test_unsent_alert_is_retried(self):
        s = {}
        ex.watchdog(s, NOW, {"prometheus": False, "alertmanager": True})
        self.assertIsNotNone(ex.watchdog(s, NOW + 600, {"prometheus": False, "alertmanager": True}))
        ex.watchdog_failed(s, "prometheus")
        self.assertIsNotNone(ex.watchdog(s, NOW + 660, {"prometheus": False, "alertmanager": True}))


class ChatId(unittest.TestCase):
    def test_reads_first_chat_id(self):
        self.assertEqual(ex.chat_id("receivers:\n  - name: x\n    telegram_configs:\n        chat_id: -1001234567890   # c\n"),
                         "-1001234567890")
        self.assertIsNone(ex.chat_id("receivers: []"))


if __name__ == "__main__":
    unittest.main()
