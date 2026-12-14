#!/usr/bin/env python3
"""Routing and quiet hours of alertmanager.yml(.example).   python3 test_routing.py [config]

Receivers come from `amtool config routes test` (the real router); which route matched and whether it is muted 22:00-07:00 Europe/Zurich is checked here, because amtool does not evaluate time intervals.
"""
import datetime as dt
import json
import os
import re
import subprocess
import sys
import unittest
from pathlib import Path
from zoneinfo import ZoneInfo

import yaml

HERE = Path(__file__).resolve().parent
DIGEST_RULES = HERE.parent / "prometheus" / "rules" / "daily-digest.yml"
CONFIG = Path(sys.argv.pop(1)).resolve() if len(sys.argv) > 1 else HERE / "alertmanager.yml.example"
IMAGE = "quay.io/prometheus/alertmanager:v0.34.1"
TEMPLATES = HERE / "templates"
CTEST = "/usr/local/libexec/fastpi/ctest.sh"  # fastpi only; elsewhere (CI) the same sandbox flags go to plain docker run
ZRH = ZoneInfo("Europe/Zurich")

# labels, receiver, muted in quiet hours
CASES = [
    ({"alertname": "DeadMansSwitch", "severity": "deadman"}, "healthchecks", False),
    ({"alertname": "AlertingHeartbeat", "severity": "heartbeat"}, "heartbeat", False),
    ({"alertname": "PublicEndpointDown", "severity": "critical"}, "critical", False),
    ({"alertname": "AutoUpdateRollbackFailed", "severity": "critical", "host": "beefy"}, "critical", False),
    ({"alertname": "MalwareQuarantined", "severity": "warning", "host": "beefy"}, "malware", False),
    ({"alertname": "MalwareFound", "severity": "warning", "host": "fastpi"}, "telegram-and-email", False),
    ({"alertname": "ContainerDown", "severity": "warning", "name": "traefik"}, "telegram-and-email", False),
    ({"alertname": "ContainerDown", "severity": "warning", "name": "authentik-server"}, "telegram-and-email", False),
    ({"alertname": "ContainerDown", "severity": "warning", "name": "jellyfin"}, "telegram", True),
    ({"alertname": "ContainerCrashLooping", "severity": "warning", "name": "authentik-server"}, "telegram", True),
    ({"alertname": "SecurityFileChanged", "severity": "warning", "host": "fastpi"}, "telegram-and-email", False),
    ({"alertname": "SshLoginOutsideLan", "severity": "warning", "source_class": "other"}, "telegram-and-email", False),
    ({"alertname": "SshLoginUnexpectedUser", "severity": "warning", "user": "mallory"}, "telegram-and-email", False),
    ({"alertname": "BeefyBackupSnapshotInFuture", "severity": "warning"}, "telegram-and-email", False),
    ({"alertname": "SsoLoginNewCountry", "severity": "warning", "host": "fastpi", "user": "tomigorn", "country": "JP"}, "telegram-and-email", False),
    ({"alertname": "SsoLoginNewCountry", "severity": "warning", "host": "fastpi", "user": "canary-test", "country": "JP", "test": "canary"}, "telegram-test", False),
    ({"alertname": "SsoLoginBlockedTravel", "severity": "high", "host": "fastpi", "user": "tomigorn", "country": "JP"}, "telegram-and-email", False),
    ({"alertname": "SsoLoginBlockedTravel", "severity": "high", "host": "fastpi", "user": "canary-test", "country": "JP", "test": "canary"}, "telegram-test", False),
    ({"alertname": "SshLoginOutsideLan", "severity": "warning", "source_class": "vpn", "notify": "digest"}, "null", None),
    ({"alertname": "SecurityScanFailing", "severity": "warning", "notify": "digest"}, "null", None),
    ({"alertname": "NewFixableImageVulnerability", "severity": "info", "notify": "digest"}, "null", None),
    ({"alertname": "AutoUpdateNightly", "severity": "info", "notify": "digest"}, "null", None),
    ({"alertname": "HostFilesystemSpaceLow", "severity": "warning", "notify": "digest"}, "null", None),
    ({"alertname": "ContainerImageUpdatesAvailable", "severity": "info", "notify": "weekly"}, "null", None),
    ({"alertname": "UnraidUpdateAvailable", "severity": "info", "notify": "weekly"}, "null", None),
    ({"alertname": "DailyDigest", "severity": "info"}, "telegram-digest", False),
    ({"alertname": "WeeklyUpdateDigest", "severity": "info"}, "telegram-digest", False),
    ({"alertname": "BeefyAwakeLong", "severity": "warning"}, "null", None),
    ({"alertname": "ClaudeRemoteRestartBlocked", "severity": "warning"}, "null", None),
    ({"alertname": "ContainerUnhealthy", "severity": "warning", "name": "jellyfin"}, "null", None),
    ({"alertname": "HostOomKill", "severity": "warning"}, "null", None),
    ({"alertname": "TlsCertExpiringSoon", "severity": "warning", "host": "sso.holy-grail.ch"}, "null", None),
    ({"alertname": "ContainerImageStale", "severity": "info", "host": "beefy"}, "null", None),
    ({"alertname": "ClamavScanStale", "severity": "info", "host": "beefy"}, "null", None),
    ({"alertname": "CveAcceptanceExpired", "severity": "info"}, "null", None),
    ({"alertname": "SomeNewInfoRule", "severity": "info"}, "null", None),
    ({"alertname": "TowerUpButNextcloudDown", "severity": "warning"}, "telegram", True),
    ({"alertname": "JobHeartbeatStale", "severity": "warning", "notify": "digest", "unit": "x.service"}, "null", None),
    ({"alertname": "SystemdUnitFailed", "severity": "warning", "notify": "digest", "unit": "x.service"}, "null", None),
    ({"alertname": "JellyfinPopularFailed", "severity": "warning", "notify": "digest"}, "null", None),
    ({"alertname": "JobHeartbeatStaleLong", "severity": "warning", "unit": "x.service"}, "telegram", True),
    ({"alertname": "SystemdUnitFailedLong", "severity": "warning", "unit": "x.service"}, "telegram", True),
    ({"alertname": "CustomizationCheckFailing", "severity": "warning", "id": "x"}, "telegram", True),
    ({"alertname": "BackupStale", "severity": "warning"}, "telegram", True),
    ({"alertname": "BeefyWakeLoop", "severity": "warning"}, "telegram", True),
    ({"alertname": "RootkitWarning", "severity": "info"}, "telegram", True),
    ({"alertname": "SecurityScanStale", "severity": "warning", "subject": "av-tower"}, "null", None),
    ({"alertname": "AlertNotificationsFailing", "severity": "info", "integration": "telegram"}, "email", False),
    ({"alertname": "AlertNotificationsFailing", "severity": "info", "integration": "email"}, "telegram", True),
    ({"alertname": "HostRebootedUnclean", "severity": "warning"}, "null", None),
    ({"alertname": "MalwareQuarantined", "severity": "warning", "host": "fastpi", "test": "eicar"}, "telegram-test", False),
    ({"alertname": "SyntheticCheck", "severity": "critical", "test": "batch"}, "telegram-test", False),
    ({"alertname": "PlugSwitchedUnexpectedly", "severity": "critical", "host": "tower", "at": "20261102004422"}, "telegram-power", False),
    ({"alertname": "ServerPowerLost", "severity": "critical", "host": "beefy", "at": "20261102004422"}, "telegram-power", False),
    ({"alertname": "ServerPowerLost", "severity": "critical", "host": "tower", "test": "home-assistant"}, "telegram-test", False),
    ({"alertname": "BeefyWakeFailed", "severity": "critical", "host": "beefy", "at": "20261102004422"}, "telegram-power", False),
    ({"alertname": "BeefyWakeRecovered", "severity": "info", "host": "beefy", "at": "20261102004422"}, "telegram-power", False),
    ({"alertname": "AiServerWakeFailed", "severity": "critical", "host": "ai-server", "at": "20261214004422"}, "telegram-power", False),
    ({"alertname": "AiServerWakeRecovered", "severity": "info", "host": "ai-server", "at": "20261214004422"}, "telegram-power", False),
    ({"alertname": "AiServerAwakeLong", "severity": "warning", "notify": "digest"}, "null", None),
]

INTRUSION = ("SshLoginOutsideLan", "SshLoginUnexpectedUser", "SecurityFileChanged", "BeefyBackupSnapshotInFuture", "SsoLoginNewCountry", "SsoLoginBlockedTravel")
MAIL_RECEIVERS = {"critical", "telegram-and-email", "malware", "heartbeat", "email"}


def matches(matcher: str, labels: dict) -> bool:
    name, op, value = re.match(r'(\w+)(=~|!~|!=|=)"?(.*?)"?$', matcher).groups()
    v = labels.get(name, "")
    if op == "=":
        return v == value
    if op == "!=":
        return v != value
    full = re.fullmatch(value, v) is not None
    return full if op == "=~" else not full


def route_for(route: dict, labels: dict) -> dict:
    for child in route.get("routes", []):
        if all(matches(m, labels) for m in child.get("matchers", [])):
            return route_for(child, labels) if child.get("routes") else child
    return route


def in_interval(intervals: list, when: dt.datetime) -> bool:
    for ti in intervals:
        local = when.astimezone(ZoneInfo(ti.get("location", "UTC")))
        minute = local.hour * 60 + local.minute
        for t in ti.get("times", []):
            start, end = (int(x[:2]) * 60 + int(x[3:]) for x in (t["start_time"], t["end_time"]))
            if start <= minute < end:
                return True
    return False


class Routing(unittest.TestCase):
    cfg = yaml.safe_load(CONFIG.read_text())

    def muted(self, labels: dict, when: dt.datetime) -> bool:
        names = route_for(self.cfg["route"], labels).get("mute_time_intervals", [])
        named = {t["name"]: t["time_intervals"] for t in self.cfg.get("time_intervals", [])}
        return any(in_interval(named[n], when) for n in names)

    def test_receivers_by_amtool(self):
        script = "".join(
            f"amtool config routes test --config.file=/c.yml --verify.receivers={rcv} "
            + " ".join(f"'{k}={v}'" for k, v in labels.items()) + f" >/dev/null || echo 'MISMATCH {rcv} {labels}'; "
            for labels, rcv, _ in CASES)
        r = subprocess.run(["docker", "run", "--rm", "--network", "none", "--user", f"{os.getuid()}", "--entrypoint", "sh",
                            "-v", f"{CONFIG}:/c.yml:ro", IMAGE, "-c", script], capture_output=True, text=True)
        self.assertEqual(r.stdout.strip(), "", r.stdout + r.stderr)

    def test_python_router_agrees(self):
        for labels, rcv, _ in CASES:
            self.assertEqual(route_for(self.cfg["route"], labels).get("receiver", self.cfg["route"]["receiver"]), rcv, labels)

    def test_quiet_hours_both_seasons(self):
        for day in ("2026-01-15", "2026-07-15"):
            for hhmm, quiet in (("21:59", False), ("22:00", True), ("03:00", True), ("06:59", True), ("07:00", False), ("12:00", False)):
                when = dt.datetime.fromisoformat(f"{day}T{hhmm}").replace(tzinfo=ZRH)
                for labels, rcv, muted in CASES:
                    if muted is None:
                        continue
                    self.assertEqual(self.muted(labels, when), muted and quiet, (day, hhmm, labels))

    def test_mail_only_for_critical_malware_heartbeat_edge(self):
        mailed = {r for _, r, _ in CASES} & MAIL_RECEIVERS
        for labels, rcv, _ in CASES:
            if rcv in mailed and "test" not in labels:
                self.assertTrue(labels.get("severity") in ("critical", "heartbeat") or labels["alertname"].startswith("Malware")
                                or labels["alertname"] in ("ContainerDown", "AlertNotificationsFailing") + INTRUSION, labels)

    def test_power_alerts_never_mail(self):
        for r in self.cfg["receivers"]:
            if r["name"] == "telegram-power":
                self.assertEqual(set(r) - {"name"}, {"telegram_configs"})

    def test_resolved_only_for_critical(self):
        for r in self.cfg["receivers"]:
            for kind in ("email_configs", "telegram_configs", "webhook_configs"):
                for c in r.get(kind, []):
                    self.assertEqual(c.get("send_resolved", True), r["name"] == "critical", (r["name"], kind))

    def test_digest_only_lists_match_the_daily_digest(self):
        rules = yaml.safe_load(DIGEST_RULES.read_text())["groups"][0]["rules"]
        expr = next(r["expr"] for r in rules if r.get("record") == "homelab:alert_digest_only")
        by_name = re.search(r'notify="",test="",alertname=~"([^"]+)"', expr).group(1)
        keep_info = re.search(r'severity="info",alertname!~"([^"]+)"', expr).group(1)
        routes = [r for r in self.cfg["route"]["routes"] if r.get("receiver") == "null"]
        self.assertIn([f'alertname=~"{by_name}"'], [r.get("matchers") for r in routes])
        self.assertIn(['severity="info"'], [r.get("matchers") for r in routes])
        for name in by_name.split("|"):
            self.assertEqual(route_for(self.cfg["route"], {"alertname": name, "severity": "warning"}).get("receiver"), "null", name)
        for name in keep_info.split("|"):
            self.assertNotEqual(route_for(self.cfg["route"], {"alertname": name, "severity": "info", "integration": "email", "host": "beefy", "at": "1"}).get("receiver"), "null", name)

    def test_warnings_once_per_episode(self):
        self.assertEqual(self.cfg["route"]["routes"][-1].get("repeat_interval"), "720h")

    def test_no_mute_on_root(self):
        self.assertNotIn("mute_time_intervals", self.cfg["route"])


RULES = HERE.parent / "prometheus" / "rules"


def rule(file: str, name: str) -> dict:
    groups = yaml.safe_load((RULES / file).read_text())["groups"]
    return next(r for g in groups for r in g["rules"] if r.get("alert") == name)


class JobHealthRouting(unittest.TestCase):
    """Short job-health episodes and self-retrying failures go to the digest; a job broken for over a day pages once."""

    def test_short_episodes_are_digest_only(self):
        for file, name in (("job-heartbeat.yml", "JobHeartbeatStale"), ("job-heartbeat.yml", "SystemdUnitFailed"), ("jellyfin-popular.yml", "JellyfinPopularFailed")):
            self.assertEqual(rule(file, name)["labels"].get("notify"), "digest", name)

    def test_over_a_day_pages(self):
        for name in ("JobHeartbeatStaleLong", "SystemdUnitFailedLong"):
            r = rule("job-heartbeat.yml", name)
            self.assertNotIn("notify", r["labels"], name)
            self.assertEqual(r["labels"]["severity"], "warning", name)
        self.assertIn("clamp_min(systemd_job_max_age_seconds, 86400)", rule("job-heartbeat.yml", "JobHeartbeatStaleLong")["expr"])
        self.assertEqual(rule("job-heartbeat.yml", "SystemdUnitFailedLong")["for"], "24h")


def alert(name: str, summary: str, description: str) -> dict:
    return {"status": "firing", "labels": {"alertname": name, "severity": "warning"}, "annotations": {"summary": summary, "description": description}}


class Template(unittest.TestCase):
    """tg.message: what happened, what to do (collapsed), one link; at most 3 summaries however big the group."""

    def render(self, alerts: list) -> str:
        data = {"status": "firing", "alerts": alerts, "commonLabels": {"alertname": alerts[0]["labels"]["alertname"], "severity": "warning"}, "commonAnnotations": {}}
        if os.path.exists(CTEST):
            sandbox = ["bash", CTEST, "-v", f"{TEMPLATES}:/t"]
        else:
            sandbox = ["docker", "run", "--rm", "-i", "--network", "none", "--read-only", "--tmpfs", "/tmp", "--cap-drop", "ALL", "--user", "65534:65534",
                       "-v", f"{TEMPLATES}:/t:ro"]
        render = 'cat > /tmp/data.json && exec amtool template render --template.glob="/t/*.tmpl" --template.data=/tmp/data.json --template.text="{{ template \\"tg.message\\" . }}"'
        r = subprocess.run([*sandbox, "--entrypoint", "sh", IMAGE, "-c", render], input=json.dumps(data), capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout.strip()

    def test_single_alert_is_summary_action_link(self):
        out = self.render([alert("JobHeartbeatStaleLong", "x.service on fastpi has not succeeded for 1d 2h", "Run <code>systemctl status x.service</code>, fix the job.")])
        self.assertEqual(out.splitlines(), [
            "🟠 <b>x.service on fastpi has not succeeded for 1d 2h</b>",
            "<blockquote expandable>👉 Run <code>systemctl status x.service</code>, fix the job.</blockquote>",
            '🔗 <a href="https://grafana.holy-grail.ch/alerting/list?search=rule%3AJobHeartbeatStaleLong">Details</a>',
        ])

    def test_big_group_lists_three_and_one_action(self):
        out = self.render([alert("CustomizationCheckFailing", f"Customization check c{i} is failing", f"Long explanation {i}. " * 20) for i in range(7)])
        lines = out.splitlines()
        self.assertEqual(lines[0], "🟠 <b>CustomizationCheckFailing · 7×</b>")
        self.assertEqual([l for l in lines if l.startswith("• ")], ["• Customization check c0 is failing", "• Customization check c1 is failing", "• Customization check c2 is failing", "• … 7 in total"])
        self.assertEqual(out.count("<blockquote"), 1)
        self.assertTrue(lines[-1].startswith("🔗 "))


if __name__ == "__main__":
    unittest.main()
