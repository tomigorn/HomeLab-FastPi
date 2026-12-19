#!/usr/bin/env python3
"""Tests for auto_update.py's pure functions. Run: python3 test_auto_update.py"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import json  # noqa: E402
import time  # noqa: E402

from auto_update import (  # noqa: E402
    SCRIPTS,
    DOCKER,
    build_refs,
    check_drift,
    crosses_major,
    drift_command,
    decide,
    drop_namespace_providers,
    failure_reason,
    find_stale,
    parse_container_lines,
    parse_conf,
    past_deadline,
    pick_digest,
    render_prom,
    render_stale_prom,
    rollback_failed_message,
    stale_plan,
    update_command,
    update_result,
)
import auto_update  # noqa: E402

DAY = 86400


def test_parse_conf_skips_comments_and_reads_columns():
    text = (
        "# tier  project  services  backups  check\n"
        "\n"
        "auto    Claude-Mockups  -  -  curl -sf http://x/\n"
        "notify  Home-Assistant  homeassistant  ./config  -\n"
    )
    assert parse_conf(text) == [
        {"tier": "auto", "project": "Claude-Mockups", "services": [], "backups": [], "check": "curl -sf http://x/"},
        {"tier": "notify", "project": "Home-Assistant", "services": ["homeassistant"], "backups": ["./config"], "check": ""},
    ]


def test_parse_conf_splits_lists_on_commas():
    row = parse_conf("auto  mouse  sabnzbd,samba  vol:a,./b  -\n")[0]
    assert row["services"] == ["sabnzbd", "samba"] and row["backups"] == ["vol:a", "./b"]


def test_parse_conf_rejects_unknown_tier():
    try:
        parse_conf("yolo  X  -  -  -\n")
    except ValueError as e:
        assert "yolo" in str(e)
    else:
        raise AssertionError("unknown tier accepted")


def test_decide_current_when_remote_digest_is_running():
    assert decide("auto", "sha256:a", ["x@sha256:a"], {}, 100, 24) == ("current", {})


def test_decide_unknown_remote_is_error():
    assert decide("auto", "", ["x@sha256:a"], {}, 100, 24)[0] == "error"


def test_decide_new_digest_starts_cooldown():
    action, entry = decide("auto", "sha256:b", ["x@sha256:a"], {}, 1000, 24)
    assert action == "waiting" and entry == {"digest": "sha256:b", "first_seen": 1000}


def test_decide_waits_until_cooldown_has_passed():
    entry = {"digest": "sha256:b", "first_seen": 1000}
    assert decide("auto", "sha256:b", ["x@sha256:a"], entry, 1000 + 23 * 3600, 24)[0] == "waiting"
    assert decide("auto", "sha256:b", ["x@sha256:a"], entry, 1000 + 24 * 3600, 24)[0] == "apply"


def test_decide_tag_moved_again_restarts_cooldown():
    entry = {"digest": "sha256:b", "first_seen": 1000}
    action, new = decide("auto", "sha256:c", ["x@sha256:a"], entry, 1000 + 2 * DAY, 24)
    assert action == "waiting" and new == {"digest": "sha256:c", "first_seen": 1000 + 2 * DAY}


def test_decide_holds_back_a_digest_that_was_rolled_back():
    entry = {"digest": "sha256:b", "first_seen": 0, "bad": True}
    assert decide("auto", "sha256:b", ["x@sha256:a"], entry, 9 * DAY, 24)[0] == "held_back"


def test_decide_notify_and_edge_never_apply():
    for tier in ("notify", "edge"):
        assert decide(tier, "sha256:b", ["x@sha256:a"], {"digest": "sha256:b", "first_seen": 0}, 9 * DAY, 24)[0] == "available"


def test_decide_edge_auto_applies_like_auto():
    assert decide("edge-auto", "sha256:b", ["x@sha256:a"], {"digest": "sha256:b", "first_seen": 0}, 9 * DAY, 24)[0] == "apply"


def test_crosses_major():
    assert crosses_major("2.11.7", "3.0.0")
    assert crosses_major("v1.2", "v2.0")
    assert not crosses_major("2.11.7", "2.12.0")
    assert not crosses_major("", "3.0.0")
    assert not crosses_major("latest", "nightly")


def test_update_command_names_services_and_backups():
    row = {"project": "Home-Assistant", "services": ["homeassistant"], "backups": ["./config"]}
    assert update_command(row) == f"SERVICES='homeassistant' {SCRIPTS}/update-project.sh {DOCKER}/Home-Assistant pull ./config"
    assert update_command({"project": "DDNS", "services": [], "backups": []}) == f"{SCRIPTS}/update-project.sh {DOCKER}/DDNS pull"


def test_namespace_provider_is_never_suggested_or_backed_up():
    row = {"project": "Movie-Downloads", "tier": "notify", "check": "",
           "services": ["gluetun", "qbittorrent", "radarr"],
           "backups": ["/srv/appdata/gluetun", "/srv/appdata/qbittorrent", "/srv/appdata/radarr"]}
    config = {"services": {"gluetun": {}, "qbittorrent": {"network_mode": "service:gluetun"},
                           "flaresolverr": {"network_mode": "service:gluetun"}, "radarr": {"network_mode": "bridge"}}}
    out = drop_namespace_providers(row, config)
    assert out["services"] == ["qbittorrent", "radarr"]
    assert out["backups"] == ["/srv/appdata/qbittorrent", "/srv/appdata/radarr"]
    assert "gluetun" not in update_command(out)
    assert row["services"][0] == "gluetun"


def test_namespace_providers_leave_rows_without_providers_alone():
    row = {"project": "DDNS", "services": [], "backups": []}
    assert drop_namespace_providers(row, {"services": {"a": {}}}) == row
    assert drop_namespace_providers(row, {}) == row


def test_repo_is_found_from_the_script_location():
    assert SCRIPTS == Path(__file__).resolve().parent and DOCKER == SCRIPTS.parent.parent


def test_pick_digest_prefers_the_platform_manifest_the_running_image_was_pulled_by():
    m = {"digest": "sha256:index", "manifests": [
        {"digest": "sha256:arm", "platform": {"os": "linux", "architecture": "arm64"}},
        {"digest": "sha256:amd", "platform": {"os": "linux", "architecture": "amd64"}}]}
    assert pick_digest(m, ["x@sha256:amd"], "amd64") == "sha256:amd"
    assert pick_digest(m, ["x@sha256:amd"], "arm64") == "sha256:index"
    assert pick_digest(m, ["x@sha256:old"], "amd64") == "sha256:index"
    assert pick_digest({"digest": "sha256:single"}, ["x@sha256:old"], "amd64") == "sha256:single"


def test_past_deadline():
    at = lambda hh, mm: time.struct_time((2026, 10, 25, hh, mm, 0, 6, 298, -1))  # noqa: E731
    assert not past_deadline("", at(23, 59))
    assert not past_deadline("04:16", at(4, 15))
    assert past_deadline("04:16", at(4, 16))
    assert past_deadline("04:16", at(5, 0))
    assert not past_deadline("04:16", at(3, 59))


def test_render_prom_one_series_per_ref_and_valid_labels():
    out = render_prom([
        {"project": "DDNS", "tier": "auto", "ref": 'a"b', "result": "updated", "from": "sha256:aaaaaaaaaaaaaaaa", "to": "sha256:bbbbbbbbbbbbbbbb"},
    ], 1234, "fastpi")
    assert 'auto_update_result{host="fastpi",project="DDNS",tier="auto",ref="a\\"b",result="updated",from="aaaaaaaaaaaa",to="bbbbbbbbbbbb"} 1' in out
    assert 'auto_update_last_run_timestamp_seconds{host="fastpi"} 1234' in out
    assert out.endswith("\n")


def _rows(n, result="available"):
    return [{"project": f"P{i}", "tier": "notify", "ref": f"registry.example.com/org/image-{i}:latest", "result": result,
             "from": "a" * 12, "to": "b" * 12, "command": "x" * 150} for i in range(n)]


def test_render_prom_caps_noteworthy_rows_and_counts_omitted():
    out = render_prom(_rows(80), 1, "beefy")
    assert out.count("auto_update_result{") < 80
    kept = out.count("auto_update_result{")
    assert f'auto_update_omitted{{host="beefy"}} {80 - kept}\n' in out


def test_render_prom_keeps_failures_before_the_rest():
    rows = _rows(80) + [{"project": "Bad", "tier": "auto", "ref": "bad:1", "result": "rolled_back", "from": "a", "to": "b"},
                        {"project": "Worse", "tier": "auto", "ref": "worse:1", "result": "rollback_failed", "from": "a", "to": "b"}]
    out = render_prom(rows, 1, "fastpi")
    assert 'project="Bad"' in out and 'project="Worse"' in out


def test_render_prom_never_drops_quiet_rows_and_omits_nothing_when_small():
    out = render_prom(_rows(3) + _rows(100, "current"), 1, "fastpi")
    assert out.count('result="current"') == 100
    assert 'auto_update_omitted{host="fastpi"} 0\n' in out


def test_render_prom_every_series_carries_the_host():
    out = render_prom(_rows(2) + _rows(2, "deferred"), 1, "beefy")
    samples = [ln for ln in out.splitlines() if ln and not ln.startswith("#")]
    assert samples and all(ln.startswith(("auto_update_result{host=\"beefy\",", "auto_update_omitted{host=\"beefy\"}", "auto_update_last_run_timestamp_seconds{host=\"beefy\"}")) for ln in samples)
    assert out.count('result="deferred"') == 2



def test_build_refs_are_the_images_of_services_with_a_build_section():
    cfg = {"services": {"app": {"image": "ghcr.io/example/app:v1"},
                        "app-helper": {"image": "app-helper:local", "build": {"context": "."}},
                        "nameless": {"build": {"context": "."}}}}
    assert build_refs(cfg) == {"app-helper:local"}
    assert build_refs({}) == set()


def test_render_prom_has_no_help_lines():
    assert "# HELP" not in render_prom(_rows(3), 1, "fastpi")


def test_rollback_failed_message_is_titled_bulleted_and_escaped():
    msg = rollback_failed_message("A<b>&", DOCKER / "A")
    assert msg.startswith("🔴 <b>Auto-update: A&lt;b&gt;&amp; is down</b>\n\n• ")
    assert "<blockquote expandable>" in msg and "<code>cd " in msg
    assert "• Update failed verification: customizations missing: a.b\n" in rollback_failed_message("A", DOCKER / "A", "customizations missing: a.b")

def test_failure_reason_names_the_missing_customizations():
    out = "  after : seerr running nohc\n  check : OK (x)\n  custom: FAIL seerr.oidc-login seerr.bar-js\n    FAIL seerr.oidc-login got: false\nROLLBACK seerr\n"
    assert failure_reason(out) == "customizations missing: seerr.oidc-login seerr.bar-js"
    assert failure_reason("  check : FAIL (curl x)\nROLLBACK a\n") == "check failed"
    assert failure_reason("  after : a exited -\nROLLBACK a\n") == "containers not running"
    assert failure_reason("OK a\n") == ""


def test_update_result_maps_the_exit_codes():
    assert [update_result(c) for c in (0, 1, 2, 3)] == ["updated", "rolled_back", "error", "rollback_failed"]
    assert failure_reason("  backup: FAIL /srv/x(missing)\nABORTED a: backup failed\n") == "backup failed: /srv/x(missing)"


def test_render_prom_carries_the_reason_of_a_rollback():
    out = render_prom([{"project": "Seerr", "tier": "auto", "ref": "s:1", "result": "rolled_back", "from": "a", "to": "b",
                        "reason": "customizations missing: seerr.oidc-login"}], 1, "beefy")
    assert ',reason="customizations missing: seerr.oidc-login"} 1' in out

def _ctr(name, ref, image, project="p", workdir="/srv/P", service="s"):
    return {"name": name, "ref": ref, "image": image, "project": project, "workdir": workdir, "service": service}


def test_parse_container_lines_reads_docker_inspect_rows():
    text = "/wiki|caddy:alpine|sha256:old|wiki|/home/pi/Projects/Docker/Wiki|wiki\n\n"
    assert parse_container_lines(text) == [_ctr("wiki", "caddy:alpine", "sha256:old", "wiki", "/home/pi/Projects/Docker/Wiki", "wiki")]


def test_find_stale_only_tag_refs_whose_tag_moved():
    cs = [_ctr("wiki", "caddy:alpine", "sha256:old"), _ctr("mock", "caddy:alpine", "sha256:new"),
          _ctr("pin", "x:1@sha256:d", "sha256:old"), _ctr("raw", "sha256:abc", "sha256:abc"), _ctr("gone", "y:1", "sha256:y")]
    stale = find_stale(cs, {"caddy:alpine": "sha256:new", "x:1@sha256:d": "sha256:zzz"})
    assert [(c["name"], c["want"]) for c in stale] == [("wiki", "sha256:new")]


ROWS = parse_conf("auto  Wiki  -  -  -\nnotify  Home-Assistant  -  -  -\nauto  mouse  sabnzbd  -  -\nedge-auto  Traefik  -  -  -\n")


def test_stale_plan_recreates_only_in_applying_tiers_and_selected_services():
    d = Path("/r/Docker")
    stale = [dict(_ctr("wiki", "caddy:alpine", "sha256:old", "wiki", "/r/Docker/Wiki", "wiki"), want="sha256:new"),
             dict(_ctr("notes", "caddy:alpine", "sha256:old", "notes", "/r/Docker/Notes", "notes"), want="sha256:new"),
             dict(_ctr("ha", "python:3", "sha256:o", "ha", "/r/Docker/Home-Assistant", "sidecar"), want="sha256:n"),
             dict(_ctr("prowlarr", "python:3", "sha256:o", "mouse", "/r/Docker/mouse", "helper"), want="sha256:n"),
             dict(_ctr("sab", "python:3", "sha256:o", "mouse", "/r/Docker/mouse", "sabnzbd"), want="sha256:n"),
             dict(_ctr("traefik", "traefik:v3", "sha256:o", "infra", "/r/Docker/Traefik", "traefik"), want="sha256:n")]
    plans, report = stale_plan(stale, ROWS, d, {})
    assert [(p["row"]["project"], p["services"]) for p in plans] == [("Wiki", ["wiki"]), ("mouse", ["sabnzbd"]), ("Traefik", ["traefik"])]
    why = {c["name"]: c["why"] for c in report}
    assert why == {"notes": "not in auto-update.conf", "ha": "tier notify", "prowlarr": "service not auto-updated"}


def test_stale_plan_holds_back_a_ref_whose_recreate_rolled_back():
    d = Path("/r/Docker")
    stale = [dict(_ctr("wiki", "caddy:alpine", "sha256:old", "wiki", "/r/Docker/Wiki", "wiki"), want="sha256:new")]
    plans, report = stale_plan(stale, ROWS, d, {"caddy:alpine": ["sha256:old", "sha256:new"]})
    assert plans == [] and report[0]["why"] == "held back (an earlier recreate rolled back)"
    plans, _ = stale_plan(stale, ROWS, d, {"caddy:alpine": ["sha256:a", "sha256:b"]})
    assert len(plans) == 1


def test_render_stale_prom_one_series_per_container_with_count_and_no_help():
    stale = [dict(_ctr("wiki", "caddy:alpine", "sha256:old", "wiki", "/r/Docker/Wiki", "wiki"), want="sha256:new")]
    text = render_stale_prom(stale, 1700000000, host="fastpi")
    assert 'container_image_stale{host="fastpi",project="wiki",service="wiki",container="wiki",image="caddy:alpine",running="old",tag="new",dir="/r/Docker/Wiki"} 1' in text
    assert 'container_image_stale_containers{host="fastpi"} 1' in text
    assert 'container_image_stale_last_run_timestamp_seconds{host="fastpi"} 1700000000' in text
    assert "# HELP" not in text
    assert 'container_image_stale_containers{host="beefy"} 0' in render_stale_prom([], 1, host="beefy")


def _c(name, ref, image, service):
    return {"name": name, "ref": ref, "image": image, "service": service}


PINNED = "alpine/socat:1.8.1.3@sha256:" + "d" * 64


def test_check_drift_container_from_latest_while_compose_pins_a_digest_is_drift_not_checked():
    cs = [_c("socket-proxy-unix", "alpine/socat:latest", "sha256:old", "socket-proxy-unix")]
    images, drift = check_drift(cs, {"socket-proxy-unix": PINNED}, {PINNED: "sha256:pinned"})
    assert images == {}
    assert [(d["name"], d["want"]) for d in drift] == [("socket-proxy-unix", PINNED)]


def test_check_drift_matching_ref_is_checked_against_the_declared_ref():
    cs = [_c("wiki", "caddy:alpine", "sha256:a", "wiki"), _c("p", PINNED, "sha256:pinned", "proxy")]
    images, drift = check_drift(cs, {"wiki": "caddy:alpine", "proxy": PINNED}, {"caddy:alpine": "sha256:a", PINNED: "sha256:pinned"})
    assert drift == [] and images == {"caddy:alpine": "sha256:a", PINNED: "sha256:pinned"}


def test_check_drift_digest_ref_on_another_image_id_is_drift():
    cs = [_c("p", PINNED, "sha256:other", "proxy")]
    images, drift = check_drift(cs, {"proxy": PINNED}, {PINNED: "sha256:pinned"})
    assert images == {} and len(drift) == 1


def test_check_drift_ignores_docker_io_spelling_and_services_compose_does_not_name():
    cs = [_c("a", "docker.io/library/caddy:alpine", "sha256:a", "a"), _c("b", "img-b", "sha256:b", "built"), _c("c", "redis", "sha256:c", "c")]
    images, drift = check_drift(cs, {"a": "caddy:alpine", "c": "redis:latest"}, {})
    assert drift == [] and set(images) == {"caddy:alpine", "img-b", "redis:latest"}


def test_drift_command_recreates_the_drifted_services():
    row = {"project": "Docker-Socket-Proxy", "services": [], "backups": []}
    assert drift_command(row, ["b", "a"]) == f"SERVICES='a b' {SCRIPTS}/update-project.sh {DOCKER}/Docker-Socket-Proxy recreate"
    row = {"project": "Portainer", "services": [], "backups": ["vol:docker_portainer_data"]}
    assert drift_command(row, ["p"]).endswith("/Portainer recreate vol:docker_portainer_data")


def test_render_prom_keeps_drift_and_recreated_rows():
    out = render_prom([{"project": "P", "tier": "notify", "ref": PINNED, "result": "drift", "from": "a", "to": "b", "command": "x"},
                       {"project": "Q", "tier": "auto", "ref": "q:1", "result": "recreated", "from": "a", "to": "b"}], 1, "fastpi")
    assert 'result="drift"' in out and 'result="recreated"' in out


def _no_docker(*a, **k):
    raise AssertionError(f"docker/subprocess called: {a}")


def _run_main(argv, tmp):
    import io
    import contextlib
    saved = (auto_update.sh, auto_update.subprocess.run, auto_update.STATE, auto_update.TEXTFILE)
    auto_update.sh = auto_update.subprocess.run = _no_docker
    auto_update.STATE, auto_update.TEXTFILE = tmp / "state", tmp / "tf"
    out, err = io.StringIO(), io.StringIO()
    try:
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            rc = auto_update.main(argv)
    finally:
        auto_update.sh, auto_update.subprocess.run, auto_update.STATE, auto_update.TEXTFILE = saved
    return rc, out.getvalue() + err.getvalue()


def test_help_and_unknown_options_print_usage_and_do_nothing():
    import tempfile
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        for argv, want in ((["--help"], 0), (["-h"], 0), (["--bogus"], 2), (["--dry-run", "--bogus"], 2), (["No-Such-Project"], 2)):
            rc, text = _run_main(argv, tmp)
            assert rc == want, (argv, rc)
            assert "Usage: auto_update.py" in text, argv
            assert not (tmp / "state").exists() and not (tmp / "tf").exists(), argv


# Projects on purpose outside auto-update.conf: parked or stopped, no live compose project.
UNMANAGED = {"LoyaltyCards", "LoyaltyCards-Sync"}
# Paused 2026-12-18 (Miniflux README "Paused"): their rows are "#paused " in the conf.
PAUSED = {"CVE-Techstack", "Miniflux", "Vulnerability-Lookup"}
# auto / edge-auto rows whose customization check does not exist yet.
NO_CHECK_YET = {"M4b-Merge-Dashboard", "DDNS", "sbb-easyride-taxreport"}


def _conf_rows():
    return parse_conf((DOCKER / "_global" / "auto-update.conf").read_text())


def _compose_projects():
    found = {f.parent.name for f in DOCKER.glob("*/docker-compose.yaml") if not f.parent.name.startswith("_")}
    return (found - {"LanguageTool"}) | {"LanguageTool/Raspi"}


def test_every_compose_project_is_in_the_conf_or_unmanaged():
    if not (DOCKER / "Traefik").exists():
        return
    listed = {r["project"] for r in _conf_rows()}
    projects = _compose_projects()
    assert not (projects - listed - UNMANAGED - PAUSED), sorted(projects - listed - UNMANAGED - PAUSED)
    assert not (listed - projects), sorted(listed - projects)
    assert not (listed & UNMANAGED)


def test_every_auto_row_has_a_post_update_check():
    if not (DOCKER / "Traefik").exists():
        return
    checks = {f.stem for f in (DOCKER / "_global" / "post-update.d").glob("*.sh")}
    need = {r["project"] for r in _conf_rows() if r["tier"] in ("auto", "edge-auto")}
    missing = {p for p in need if Path(p).name not in checks} - NO_CHECK_YET
    assert not missing, sorted(missing)
    assert not (NO_CHECK_YET - need)


def test_paused_projects_have_their_checks_parked():
    if not (DOCKER / "Traefik").exists():
        return
    d = DOCKER / "_global" / "post-update.d"
    assert not [p for p in PAUSED if (d / f"{p}.sh").exists()], "paused project still checked by post-update-check.sh all"
    assert not [p for p in PAUSED if not (d / "paused" / f"{p}.sh").exists()], "paused check missing in post-update.d/paused/"


def test_seerr_sidecars_auto_update_each_with_its_own_check():
    if not (DOCKER / "Seerr").exists():
        return
    seerr = [r for r in _conf_rows() if r["project"] == "Seerr"]
    assert all(r["services"] for r in seerr)
    rows = {s: r for r in seerr for s in r["services"]}
    for svc in ("seerr-proxy", "download-now"):
        assert rows[svc]["tier"] == "auto", svc
        assert rows[svc]["services"] == [svc], svc
        assert rows[svc]["check"], svc
    assert "seerr" not in rows


def _rows_of(project):
    return [r for r in _conf_rows() if r["project"] == project]


def test_cup_auto_updates_with_a_functional_check():
    if not (DOCKER / "Cup").exists():
        return
    (row,) = _rows_of("Cup")
    assert row["tier"] == "auto" and row["services"] == [] and "172.24.0.1:8000/api/v3/json" in row["check"]


GRAFANA_EXPORTERS = {"node-exporter", "blackbox-exporter", "blackbox-exporter-wan", "json-exporter"}
GRAFANA_CORE = {"prometheus", "alertmanager", "grafana", "influxdb", "telegraf"}


def test_grafana_exporters_auto_update_and_the_core_stays_notify():
    if not (DOCKER / "grafana").exists():
        return
    rows = {r["tier"]: r for r in _rows_of("grafana")}
    assert sorted(rows) == ["auto", "notify"]
    assert set(rows["auto"]["services"]) == GRAFANA_EXPORTERS
    assert "exporters-scraped" in rows["auto"]["check"]
    assert (DOCKER / "grafana" / "scripts" / "exporters-scraped.sh").exists()
    assert set(rows["notify"]["services"]) == GRAFANA_CORE
    assert rows["notify"]["backups"] == ["vol:monitoring__grafana_grafana_data", "vol:monitoring__grafana_influxdb_data"]


# The manual update command backs these up; their tiers stay as they are.
BACKED_UP = {
    "mouse": ("notify", ["/mnt/seagate-red/qbittorrent/config", "/mnt/seagate-red/sabnzbd/config", "vol:mouse_mousehole", "vol:mouse_gluetun-data"]),
    "Authentik": ("edge", ["vol:authentik_database-pg18"]),
    "Portainer": ("notify", ["vol:docker_portainer_data"]),
    "WireguardVPN": ("edge", ["./wg-easy-v15"]),
    "CrowdSec": ("edge", ["vol:crowdsec_crowdsec_data", "vol:crowdsec_crowdsec_config"]),
}


def test_stateful_rows_back_up_their_data_and_keep_their_tier():
    if not (DOCKER / "Authentik").exists():
        return
    for project, (tier, backups) in BACKED_UP.items():
        (row,) = _rows_of(project)
        assert (row["tier"], row["backups"]) == (tier, backups), project


def test_jellyfin_popular_auto_updates_and_jellyfin_stays_notify():
    if not (DOCKER / "Jellyfin").exists():
        return
    rows = {s: r for r in _rows_of("Jellyfin") for s in r["services"]}
    assert all(r["services"] for r in _rows_of("Jellyfin"))
    assert rows["popular"]["tier"] == "auto" and rows["popular"]["services"] == ["popular"]
    assert "hss-popular/health" in rows["popular"]["check"]
    assert rows["jellyfin"]["tier"] == "notify" and rows["jellyfin"]["services"] == ["jellyfin"]
    assert rows["jellyfin"]["backups"] == ["/srv/appdata/jellyfin"]


def test_every_docker_socket_proxy_is_pinned_by_digest():
    found = 0
    for f in DOCKER.glob("*/docker-compose.yaml"):
        for line in f.read_text().splitlines():
            if line.strip().startswith("image:") and "docker-socket-proxy" in line:
                found += 1
                assert "@sha256:" in line, f"{f.parent.name}: {line.strip()}"
    assert found or not (DOCKER / "_global").exists()


def test_apply_pull_skips_locally_built_services():
    calls = []

    def fake_sh(cmd, timeout=600, **kw):
        calls.append(cmd)
        return type("R", (), {"returncode": 1, "stderr": "", "stdout": ""})()

    real = auto_update.sh
    auto_update.sh = fake_sh
    try:
        auto_update.apply({"project": "X", "services": [], "backups": [], "check": "-"}, ["img:1"], {"img:1": "sha"},
                          {"services": {"x": {"image": "img:1"}}})
    finally:
        auto_update.sh = real
    pull = next(c for c in calls if c[:3] == ["docker", "compose", "pull"])
    assert "--ignore-buildable" in pull


def test_suggested_commands_carry_the_rows_check():
    import shlex
    check = "curl -sf http://x/ | python3 -c 'import sys'"
    row = {"project": "Cup", "tier": "notify", "services": [], "backups": ["vol:v"], "check": check}
    c = _ctr("cup", "cup:1", "sha:a", project="cup", workdir=str(DOCKER / "Cup"), service="cup")
    for cmd in (update_command(row), drift_command(row, ["cup"]), auto_update.stale_command(c, row)):
        words = shlex.split(cmd)
        assert words[0] == "CHECK=" + check, cmd
        assert any(w.endswith("update-project.sh") for w in words), cmd
    plain = dict(row, check="")
    for cmd in (update_command(plain), drift_command(plain, ["cup"]), auto_update.stale_command(c, plain), auto_update.stale_command(c)):
        assert "CHECK=" not in cmd, cmd


def test_authentik_check_waits_out_the_totp_window():
    rows = _rows_of("Authentik")
    assert rows and all(r["check"].startswith("sleep 35;") for r in rows), rows


def _fake_apply_env(run_exc=None):
    """Fakes for apply(): docker via sh, update-project.sh via subprocess.run. -> (sh calls, update-project.sh calls, restore)."""
    calls, runs = [], []
    R = type("R", (), {})

    def res(rc=0, out=""):
        r = R()
        r.returncode, r.stdout, r.stderr = rc, out, ""
        return r

    def fake_sh(cmd, timeout=600, **kw):
        calls.append(cmd)
        if cmd[:5] == ["docker", "image", "inspect", "-f", "{{.Id}}"]:
            return res(0, "sha:new\n")
        return res(0, "")

    def fake_run(cmd, **kw):
        runs.append((cmd, kw.get("env", {})))
        if run_exc:
            raise run_exc
        return res(0, "OK\n")

    saved = (auto_update.sh, auto_update.subprocess.run, auto_update.oob)
    auto_update.sh, auto_update.subprocess.run, auto_update.oob = fake_sh, fake_run, lambda msg: calls.append(["oob", msg])

    def restore():
        auto_update.sh, auto_update.subprocess.run, auto_update.oob = saved
    return calls, runs, restore


TWO_SERVICES = {"name": "p",
                "services": {"a": {"image": "img:a", "volumes": [{"type": "volume", "source": "adata", "target": "/d"}]},
                             "b": {"image": "img:b", "volumes": [{"type": "bind", "source": "/data/b", "target": "/d"}]}},
                "volumes": {"adata": {"name": "p_adata"}}}


def test_apply_pulls_and_recreates_only_the_services_of_due_refs():
    row = {"project": "P", "tier": "auto", "services": [], "backups": ["vol:p_adata", "/data/b"], "check": "true"}
    calls, runs, restore = _fake_apply_env()
    try:
        out, _ = auto_update.apply(row, ["img:a"], {"img:a": "sha:old", "img:b": "sha:b"}, TWO_SERVICES)
    finally:
        restore()
    pull = next(c for c in calls if c[:3] == ["docker", "compose", "pull"])
    assert pull[-1] == "a" and "b" not in pull, pull
    (cmd, env), = runs
    assert env["SERVICES"] == "a", env["SERVICES"]
    assert cmd[3:] == ["vol:p_adata"], cmd
    assert out == {"img:a": "updated"}, out


def test_apply_update_project_timeout_is_a_failed_rollback_not_a_crash():
    import subprocess
    row = {"project": "P", "tier": "auto", "services": [], "backups": [], "check": ""}
    calls, runs, restore = _fake_apply_env(run_exc=subprocess.TimeoutExpired("update-project.sh", 1800))
    try:
        out, reason = auto_update.apply(row, ["img:a"], {"img:a": "sha:old"}, TWO_SERVICES)
    finally:
        restore()
    assert out == {"img:a": "rollback_failed"}, out
    assert "timed out" in reason, reason
    assert any(c[0] == "oob" for c in calls)


def test_a_timeout_in_one_row_still_saves_state_and_metrics():
    import subprocess
    import tempfile
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        (tmp / "conf").write_text("auto  P1  -  -  -\nauto  P2  -  -  -\n")

        def remote(ref, running):
            if ref == "p1:1":
                raise subprocess.TimeoutExpired("imagetools", 120)
            return "sha256:new"
        patch = {"CONF": tmp / "conf", "STATE": tmp / "state", "TEXTFILE": tmp / "tf",
                 "compose_config": lambda row: {"services": {}},
                 "project_images": lambda row, config: ({row["project"].lower() + ":1": "sha:old"}, []),
                 "repo_digests": lambda img: ["x@sha256:old"],
                 "remote_digest": remote,
                 "fix_stale": lambda rows, state, results, applied, dry, skip=frozenset(): applied,
                 "write_stale_prom": lambda: None, "registry_login": lambda: "stored"}
        saved = {k: getattr(auto_update, k) for k in patch}
        for k, v in patch.items():
            setattr(auto_update, k, v)
        try:
            try:
                auto_update.main([])
            except subprocess.TimeoutExpired:
                pass
        finally:
            for k, v in saved.items():
                setattr(auto_update, k, v)
        state = json.loads((tmp / "state" / "state.json").read_text()) if (tmp / "state" / "state.json").exists() else None
        prom = (tmp / "tf" / "auto_update.prom").read_text() if (tmp / "tf" / "auto_update.prom").exists() else ""
    assert state is not None and "P2|p2:1" in state, state
    assert 'project="P1"' in prom and 'result="error"' in prom, prom
    assert 'project="P2"' in prom, prom


def test_a_run_logs_in_to_docker_hub_first():
    import tempfile
    calls = []
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        (tmp / "conf").write_text("")
        patch = {"CONF": tmp / "conf", "STATE": tmp / "state", "TEXTFILE": tmp / "tf", "registry_login": lambda: calls.append(1) or "anonymous",
                 "fix_stale": lambda rows, state, results, applied, dry, skip=frozenset(): applied, "write_stale_prom": lambda: None}
        saved = {k: getattr(auto_update, k) for k in patch}
        for k, v in patch.items():
            setattr(auto_update, k, v)
        try:
            assert auto_update.main(["--dry-run"]) == 0
        finally:
            for k, v in saved.items():
                setattr(auto_update, k, v)
    assert calls == [1]


def test_bump_flag_hands_over_to_version_bump():
    import contextlib
    import io
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        rc = auto_update.main(["--bump", "--help"])
    assert rc == 0 and "Weekly version bump" in out.getvalue(), out.getvalue()


if __name__ == "__main__":
    import traceback
    fns = [(n, f) for n, f in sorted(globals().items()) if n.startswith("test_") and callable(f)]
    bad = 0
    for n, f in fns:
        try:
            f()
        except Exception:  # noqa: BLE001
            bad += 1
            print(f"FAIL {n}")
            traceback.print_exc()
    print(f"\n{len(fns) - bad}/{len(fns)} passed")
    sys.exit(1 if bad else 0)

