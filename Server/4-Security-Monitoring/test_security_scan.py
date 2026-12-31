#!/usr/bin/env python3
"""Tests for security_scan.py's pure functions.

Only the pure seams are tested. The I/O shell (git fetch, gitleaks, apt, Trivy)
is verified by running the real thing once at install time - mocking a git
mirror would test the mock.

Run: python3 -m pytest test_security_scan.py -q
  or: python3 test_security_scan.py
"""
import atexit
import shutil
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import security_scan  # noqa: E402
from security_scan import (  # noqa: E402
    NoData,
    classify_secret_file,
    collect_av,
    collect_download_integrity,
    collect_media,
    collect_updates,
    audit_samples,
    count_failed_logins,
    classify_source,
    parse_ssh_logins,
    integrity_samples,
    integrity_diff,
    integrity_targets,
    hash_file,
    new_findings,
    parse_audit_output,
    parse_chkrootkit,
    parse_chkrootkit_detail,
    parse_cup,
    cup_missing_reason,
    parse_lynis_report,
    parse_rkhunter,
    repo_leak_samples,
    filter_exposition,
    parse_infected_list,
    parse_quarantine_index,
    hit_title,
    hit_mode,
    count_fixable,
    is_template,
    looks_like_secret_file,
    parse_apt_upgradable,
    parse_trivy,
    image_only_local,
    dockerfile_bases,
    parse_local_bases,
    parse_unraid_check,
    scan_all_images,
    unraid_samples,
    render_metrics,
    triage_findings,
    parse_env,
    resolve_vars,
    compose_images,
    code_image_refs,
    fixable_findings,
    diff_findings,
    sbom_refresh_order,
    new_vuln_samples,
    baseline_new_images,
)


# --- is_template / looks_like_secret_file ----------------------------------

def test_env_is_a_secret_file():
    assert looks_like_secret_file("Docker/Jellyfin/.env")


def test_pem_and_key_are_secret_files():
    assert looks_like_secret_file("Docker/Jenkins/app.private-key.pem")
    assert looks_like_secret_file("certs/tls.key")


def test_home_assistant_secrets_yaml_is_a_secret_file():
    # Named by convention rather than extension, so it needs its own case.
    assert looks_like_secret_file("Docker/Home-Assistant/config/secrets.yaml")


def test_backup_copies_of_secret_files_are_still_secret_files():
    # The classic accident: a .env copied aside while debugging. `.gitignore`
    # entries for `.env` do NOT match `.env.bak`, so these are genuinely
    # committable, which makes them the highest-value case here - and the
    # original suffix-only matcher missed every one of them.
    for p in (".env.bak", ".env.old", ".env.save", "Docker/X/.env.orig",
              "config/secrets.yaml.backup", "certs/tls.key.old"):
        assert looks_like_secret_file(p), p


def test_backup_copies_are_not_treated_as_templates():
    assert not is_template(".env.bak")
    assert classify_secret_file(".env.bak", tracked=False, ignored=False) == "at_risk"


def test_template_suffix_after_the_secret_name_is_recognised():
    # secrets.yaml.example: the template marker trails the secret name, so a
    # final-suffix test sees ".example" and nothing else.
    assert looks_like_secret_file("Docker/Home-Assistant/config/secrets.yaml.example")
    assert is_template("Docker/Home-Assistant/config/secrets.yaml.example")


def test_stacked_suffixes_still_resolve():
    assert looks_like_secret_file(".env.example.old")


def test_key_material_with_a_format_suffix_is_recognised():
    # Found unchecked on fastpi on 2026-10-09: an RSA private key named
    # ...private-key.pem.PKCS8. A final-suffix test sees ".PKCS8", which is not
    # in any list, so the actual key material went unexamined.
    assert looks_like_secret_file("Docker/Jenkins/secrets/ci.2025-10-24.private-key.pem.PKCS8")
    assert looks_like_secret_file("certs/server.pem.der")


def test_terraform_state_is_a_secret_file():
    # tfstate stores provider credentials, generated passwords and private keys
    # in PLAINTEXT. Found untracked AND unignored in this repo on 2026-10-09
    # (Terraform/HelloWorld/terraform.tfstate), i.e. one `git add -A` from a
    # public push.
    assert looks_like_secret_file("Terraform/HelloWorld/terraform.tfstate")
    assert looks_like_secret_file("infra/terraform.tfstate.backup")
    assert looks_like_secret_file("env/prod.tfvars")


def test_other_key_container_formats_are_recognised():
    for p in ("a.jks", "a.keystore", "a.p8", "a.ppk", "vault.kdbx",
              "client.ovpn", "backup.gpg", "msg.asc", "store.p12"):
        assert looks_like_secret_file(p), p


def test_ssh_private_keys_by_conventional_name():
    assert looks_like_secret_file(".ssh/id_rsa")
    assert looks_like_secret_file("deploy/id_ed25519")
    # The .pub half is public by definition and must not be flagged.
    assert not looks_like_secret_file(".ssh/id_rsa.pub")


def test_certificates_are_not_secrets():
    # A certificate is public; flagging it is noise that buries the key beside it.
    for p in ("tls.crt", "chain.cer", "ca-bundle.crt"):
        assert not looks_like_secret_file(p), p


def test_words_merely_containing_key_are_not_secret_files():
    # Guard against the obvious over-correction.
    for p in ("docs/keyboard-layout.md", "src/monkey.py", "notes/keynote.txt",
              "Docker/X/keys-howto.md", "conda/environment.yml", "lib/pemdas.js",
              "docs/secretary-notes.md", "Docker/X/docker-compose.yaml"):
        assert not looks_like_secret_file(p), p


def test_ordinary_files_are_not_secret_files():
    assert not looks_like_secret_file("docker-compose.yaml")
    assert not looks_like_secret_file("README.md")
    assert not looks_like_secret_file("Docker/Cup/cup.json")


def test_example_and_sample_are_templates():
    assert is_template("Docker/Jellyfin/.env.example")
    assert is_template("Docker/cloudflared/secrets.example/tunnel_token.secret")
    assert is_template("config/secrets.yaml.sample")


def test_real_env_is_not_a_template():
    assert not is_template("Docker/Jellyfin/.env")


# --- classify_secret_file --------------------------------------------------

def test_ignored_env_is_ok():
    assert classify_secret_file(".env", tracked=False, ignored=True) == "ok"


def test_tracked_real_secret_is_exposed():
    # The worst case: it is in the public repo right now.
    assert classify_secret_file("Docker/X/.env", tracked=True, ignored=False) == "exposed"


def test_tracked_template_is_a_template_not_exposed():
    # The four .example files found on 2026-10-09 must not read as leaks.
    assert classify_secret_file(".env.example", tracked=True, ignored=False) == "template"
    assert classify_secret_file(
        "Docker/Jenkins/secrets.example/ci.private-key.pem", tracked=True, ignored=False
    ) == "template"


def test_untracked_and_unignored_is_at_risk():
    # `git add -A` would commit this. The gap that actually bites.
    assert classify_secret_file("Docker/New/.env", tracked=False, ignored=False) == "at_risk"


def test_ignored_beats_tracked_only_for_templates():
    # A tracked file is exposed even if a later .gitignore rule matches it:
    # gitignore does not apply to already-tracked files, a classic trap.
    assert classify_secret_file("Docker/X/.env", tracked=True, ignored=True) == "exposed"


# --- triage_findings -------------------------------------------------------

def test_triage_counts_by_rule():
    got = triage_findings([
        {"RuleID": "oidc-client-secret"},
        {"RuleID": "oidc-client-secret"},
        {"RuleID": "bcrypt-hash"},
    ])
    assert got == {"oidc-client-secret": 2, "bcrypt-hash": 1}


def test_triage_of_clean_report_is_empty():
    assert triage_findings([]) == {}


def test_triage_handles_missing_ruleid():
    assert triage_findings([{}]) == {"unknown": 1}


# --- parse_apt_upgradable --------------------------------------------------

APT = """Listing...
libc6/noble-updates 2.39-0ubuntu8.3 arm64 [upgradable from: 2.39-0ubuntu8.2]
openssl/noble-security 3.0.13-0ubuntu3.4 arm64 [upgradable from: 3.0.13-0ubuntu3.3]
curl/noble-security 8.5.0-2ubuntu10.6 arm64 [upgradable from: 8.5.0-2ubuntu10.5]
"""


def test_apt_counts_total_and_security():
    assert parse_apt_upgradable(APT) == {"total": 3, "security": 2}


def test_apt_empty_list_is_zero_not_an_error():
    assert parse_apt_upgradable("Listing...\n") == {"total": 0, "security": 0}


def test_apt_ignores_warning_noise():
    # apt writes WARNING/N: lines to stdout in some configurations.
    noisy = "WARNING: apt does not have a stable CLI interface.\n" + APT
    assert parse_apt_upgradable(noisy) == {"total": 3, "security": 2}


# --- parse_trivy -----------------------------------------------------------

def test_trivy_counts_by_severity():
    got = parse_trivy({"Results": [
        {"Vulnerabilities": [{"Severity": "CRITICAL"}, {"Severity": "HIGH"}]},
        {"Vulnerabilities": [{"Severity": "high"}]},
    ]})
    assert got["CRITICAL"] == 1 and got["HIGH"] == 2


def test_trivy_clean_image_has_no_results_key():
    # Trivy omits Results entirely for an image with nothing found, and emits
    # Vulnerabilities: null for a scanned-but-clean target. Both mean zero.
    assert parse_trivy({})["CRITICAL"] == 0
    assert parse_trivy({"Results": [{"Vulnerabilities": None}]})["HIGH"] == 0


def test_fixable_counts_only_vulns_with_a_fixed_version():
    # The distinction that makes the number honest: a CVE with no FixedVersion
    # cannot be resolved by ANY image update, so counting it in a backlog
    # implies work that does not exist. fastpi's 315 CRITICAL is only a to-do
    # list to the extent that it is fixable.
    rep = {"Results": [{"Vulnerabilities": [
        {"Severity": "CRITICAL", "FixedVersion": "1.2.3"},
        {"Severity": "CRITICAL"},                     # upstream has no fix yet
        {"Severity": "CRITICAL", "FixedVersion": ""},  # present but empty
        {"Severity": "HIGH", "FixedVersion": "2.0"},
    ]}]}
    # CRITICAL is 1, not 2: of the three criticals only one carries a usable
    # FixedVersion. The empty string must be treated as "no fix", because that
    # is what Trivy emits for a vulnerability whose fix is not yet released.
    assert count_fixable(rep) == {"CRITICAL": 1, "HIGH": 1, "MEDIUM": 0,
                                  "LOW": 0, "UNKNOWN": 0}


def test_fixable_on_a_clean_report_is_all_zero():
    assert count_fixable({})["CRITICAL"] == 0
    assert count_fixable({"Results": [{"Vulnerabilities": None}]})["HIGH"] == 0


def test_fixable_never_exceeds_total():
    rep = {"Results": [{"Vulnerabilities": [
        {"Severity": "CRITICAL", "FixedVersion": "1"},
        {"Severity": "CRITICAL"},
    ]}]}
    tot = parse_trivy(rep)
    fix = count_fixable(rep)
    for sev in tot:
        assert fix[sev] <= tot[sev], sev


def test_trivy_unknown_severity_is_not_dropped():
    assert parse_trivy({"Results": [{"Vulnerabilities": [{}]}]})["UNKNOWN"] == 1


# --- render_metrics --------------------------------------------------------

def test_render_emits_help_and_type_once_per_metric():
    out = render_metrics(
        [("m", {"a": "1"}, 1), ("m", {"a": "2"}, 2)], {"m": "a help string"}
    )
    assert out.count("# HELP m ") == 1
    assert out.count("# TYPE m gauge") == 1
    assert 'm{a="1"} 1' in out and 'm{a="2"} 2' in out


def test_render_drops_duplicate_label_sets():
    # node-exporter rejects the whole file on a duplicate series; the first one wins.
    out = render_metrics([("m", {"a": "1", "b": "2"}, 1), ("m", {"b": "2", "a": "1"}, 9), ("m", {"a": "3"}, 3)], {})
    assert out.count('m{a="1",b="2"}') == 1 and 'm{a="1",b="2"} 1' in out and 'm{a="3"} 3' in out


def test_render_puts_help_before_first_sample():
    # node-exporter discards the entire file if HELP follows a sample, which
    # would silently drop every metric here, not just the malformed one.
    out = render_metrics([("m", {}, 1)], {"m": "h"}).splitlines()
    assert out.index("# HELP m h") < out.index("m 1")


def test_render_sorts_labels_for_stable_output():
    out = render_metrics([("m", {"b": "2", "a": "1"}, 1)], {})
    assert 'm{a="1",b="2"} 1' in out


def test_render_escapes_quotes_in_label_values():
    out = render_metrics([("m", {"f": 'a"b'}, 1)], {})
    assert 'f="a\\"b"' in out


def test_render_formats_integers_without_decimal_point():
    assert "m 1\n" in render_metrics([("m", {}, 1.0)], {})


def test_render_keeps_timestamp_precision():
    # Staleness alerts compare this against time(), so it must not be truncated.
    out = render_metrics([("t", {}, 1791530508.342)], {})
    assert "1791530508.342" in out


def test_render_ends_with_newline():
    # A file without a trailing newline makes node-exporter log a parse error.
    assert render_metrics([("m", {}, 1)], {}).endswith("\n")


# --- av: remote clamav.prom pull --------------------------------------------

CLAMAV_PROM = """# TYPE clamav_infected_last_run gauge
clamav_infected_last_run{host="beefy",mode="new"} 0
# TYPE clamav_last_run_timestamp_seconds gauge
clamav_last_run_timestamp_seconds{host="beefy",mode="new"} 1792440055
clamav_signature_age_seconds{host="beefy"} 4.8895e4
"""


def test_exposition_keeps_valid_clamav_lines_verbatim():
    assert filter_exposition(CLAMAV_PROM) == CLAMAV_PROM


def test_exposition_drops_metrics_without_clamav_prefix():
    out = filter_exposition(CLAMAV_PROM + "# TYPE node_load1 gauge\nnode_load1 3\nsecurity_scan_errors{subject=\"x\"} 1\n")
    assert "node_load1" not in out and "security_" not in out
    assert "clamav_infected_last_run" in out


def test_exposition_drops_malformed_lines():
    bad = ("clamav_x{host=\"beefy\" 1\n"       # unclosed label set
           "clamav_y{host=beefy} 1\n"           # unquoted label value
           "clamav_z{host=\"b\"} notanumber\n"
           "clamav_w\n"
           "garbage line here\n"
           "clamav_ok{host=\"b\"} 1 1792440055000\n")
    assert filter_exposition(bad) == "clamav_ok{host=\"b\"} 1 1792440055000\n"


def test_exposition_accepts_special_float_values():
    for v in ("NaN", "+Inf", "-Inf", "-1.5", "1e3"):
        assert filter_exposition(f"clamav_a {v}\n") == f"clamav_a {v}\n", v


def test_exposition_drops_duplicate_or_late_type_lines():
    # node-exporter rejects the whole file when TYPE repeats or follows a sample.
    text = ("clamav_a 1\n# TYPE clamav_a gauge\n"
            "# TYPE clamav_b gauge\n# TYPE clamav_b gauge\nclamav_b 2\n")
    assert filter_exposition(text) == "clamav_a 1\n# TYPE clamav_b gauge\nclamav_b 2\n"


def test_exposition_of_empty_or_foreign_file_is_empty():
    assert filter_exposition("") == ""
    assert filter_exposition("# just a comment\nfoo 1\n") == ""


def test_infected_list_parses_path_tab_signature():
    text = "/scan/dl/a.exe\tWin.Test.EICAR_HDB-1\n\n/scan/b b.zip\tPUA.Foo\n"
    assert parse_infected_list(text) == [("/scan/dl/a.exe", "Win.Test.EICAR_HDB-1"), ("/scan/b b.zip", "PUA.Foo")]


def test_infected_list_without_signature_is_kept():
    assert parse_infected_list("/scan/x\n") == [("/scan/x", "unknown")]


def test_infected_list_empty_is_no_hits():
    assert parse_infected_list("") == []


def _tmp_dirs():
    import tempfile
    d = Path(tempfile.mkdtemp())
    atexit.register(shutil.rmtree, d, True)
    security_scan.TEXTFILE = d / "textfile"
    security_scan.STATE = d / "state"
    security_scan.TEXTFILE.mkdir()
    security_scan.STATE.mkdir()
    return d


def test_av_publishes_clamav_file_and_hit_list():
    d = _tmp_dirs()
    files = {"prom": CLAMAV_PROM, "hook": None, "infected": "/scan/a.exe\tEICAR\n"}
    samples = collect_av("beefy", lambda what: files[what])
    assert (d / "textfile" / "clamav_beefy.prom").read_text() == CLAMAV_PROM
    assert (d / "state" / "last-infected-beefy.txt").read_text() == "/scan/a.exe\tEICAR\n"
    assert ("security_av_infected_info", {"host": "beefy", "path": "/scan/a.exe", "signature": "EICAR"}, 1) in samples


def test_av_missing_remote_file_is_no_data_and_keeps_old_file():
    # The scanners on beefy/tower may not have run yet: missing means stale, not zero and not an error.
    d = _tmp_dirs()
    (d / "textfile" / "clamav_tower.prom").write_text("old\n")
    try:
        collect_av("tower", lambda what: None)
        raise AssertionError("expected NoData")
    except NoData:
        pass
    assert (d / "textfile" / "clamav_tower.prom").read_text() == "old\n"


def test_av_file_without_any_clamav_sample_is_no_data():
    d = _tmp_dirs()
    try:
        collect_av("tower", lambda what: "# TYPE x gauge\nfoo 1\n" if what == "prom" else "")
        raise AssertionError("expected NoData")
    except NoData:
        pass
    assert not (d / "textfile" / "clamav_tower.prom").exists()


def test_av_hit_list_is_capped():
    _tmp_dirs()
    many = "".join(f"/scan/f{i}\tSig\n" for i in range(100))
    samples = collect_av("beefy", lambda what: CLAMAV_PROM if what == "prom" else many)
    assert len([s for s in samples if s[0] == "security_av_infected_info"]) == security_scan.AV_HIT_LIMIT


def test_av_also_publishes_the_beefy_hook_file():
    d = _tmp_dirs()
    hook = 'clamav_infected_last_run{host="beefy",mode="hook"} 0\nclamav_infected_total{host="beefy",mode="hook"} 2\n'
    files = {"prom": CLAMAV_PROM, "hook": hook, "infected": ""}
    collect_av("beefy", lambda what: files[what])
    assert (d / "textfile" / "clamav_hook_beefy.prom").read_text() == hook


def test_av_missing_hook_file_is_skipped_not_no_data():
    d = _tmp_dirs()
    (d / "textfile" / "clamav_hook_beefy.prom").write_text("old\n")
    files = {"prom": CLAMAV_PROM, "hook": None, "infected": ""}
    collect_av("beefy", lambda what: files[what])
    assert (d / "textfile" / "clamav_beefy.prom").exists()
    assert (d / "textfile" / "clamav_hook_beefy.prom").read_text() == "old\n"


INDEX = ("2026-10-26T20:48:49+01:00\t/scan/ssd-hot/usenet/complete/clamav-test-sync/Clamav.Test.Sync.exe\tEicar-Test-Signature\n"
         "2026-10-26T19:53:44+00:00\t/scan/ssd-hot/usenet/complete/clamav-test-imported/media/Clamav Test Bg - S01E01.mkv\tEicar-Test-Signature\n")
NEW_HIT = "2026-10-27T10:00:00+01:00\t/scan/ssd-hot/torrents/complete/Some.Show.S01/Some.Show.S01E01.mkv\tWin.Trojan.X-1\n"
LATER = 1793091600.0   # 2026-10-27T10:00:00+01:00


def _hits(host, index, infected="", now=LATER, hits=None):
    return security_scan.collect_av_hits(host, lambda what: {"index": index, "infected": infected, "hits": hits}[what], now=now)


def _hit_series(samples):
    return [s for s in samples if s[0] == "clamav_quarantine_hit_first_seen_timestamp_seconds"]


def test_quarantine_index_parses_lines_and_marks_restored():
    hits = parse_quarantine_index("2026-10-26T20:48:49+01:00\t/scan/a.exe\tEICAR\n"
                                  "2026-10-26T21:00:00+01:00\t/scan/b.exe\tEICAR\trestored 2026-10-26T22:00:00+01:00\n"
                                  "garbage line\n\n")
    assert [(h["path"], h["signature"], h["restored"]) for h in hits] == [("/scan/a.exe", "EICAR", False), ("/scan/b.exe", "EICAR", True)]
    assert hits[0]["ts"] == 1793044129.0


def test_hit_title_is_the_download_folder_else_the_parent():
    assert hit_title("/scan/ssd-hot/usenet/complete/clamav-test-imported/media/x.mkv") == "clamav-test-imported"
    assert hit_title("/scan/seagate-red/qbittorrent/downloads/Some.Album/a.exe") == "Some.Album"
    assert hit_title("/scan/appdata/nextcloud/data/a.exe") == "data"


def test_hit_mode_scan_when_in_the_nightly_list_else_hook_or_queue_by_media_name():
    assert hit_mode("beefy", "/scan/x/a.mkv", {"/scan/x/a.mkv"}) == "scan"
    assert hit_mode("beefy", "/scan/x/a.mkv", set()) == "queue"
    assert hit_mode("beefy", "/scan/x/a.exe", set()) == "hook"
    assert hit_mode("fastpi", "/scan/x/a.exe", set()) == "scan"
    assert hit_mode("tower", "/scan/x/a.mkv", set()) == "scan"


def test_av_hits_first_run_baselines_lines_before_the_cutoff():
    # The EICAR tests of 2026-10-26 were in index.txt before this alert existed: no alert for them.
    _tmp_dirs()
    assert _hit_series(_hits("beefy", INDEX)) == []


def test_av_hits_new_line_gives_one_series_with_its_details():
    d = _tmp_dirs()
    import os, time as _t
    os.environ["TZ"] = "Europe/Zurich"
    _t.tzset()
    _hits("beefy", INDEX, now=LATER - 600)
    series = _hit_series(_hits("beefy", INDEX + NEW_HIT))
    assert series == [("clamav_quarantine_hit_first_seen_timestamp_seconds",
                       {"host": "beefy", "mode": "queue", "title": "Some.Show.S01", "file": "Some.Show.S01E01.mkv",
                        "path": "/scan/ssd-hot/torrents/complete/Some.Show.S01/Some.Show.S01E01.mkv",
                        "signature": "Win.Trojan.X-1", "time": "Tue, 27 Oct 2026 10:00:00"}, LATER)]
    assert (d / "state" / "av-hits-seen-beefy.json").exists()


def test_av_hits_keep_first_seen_time_and_end_after_24h():
    _tmp_dirs()
    _hits("beefy", INDEX, now=LATER - 600)
    _hits("beefy", INDEX + NEW_HIT, now=LATER)
    assert _hit_series(_hits("beefy", INDEX + NEW_HIT, now=LATER + 3600))[0][2] == LATER
    assert _hit_series(_hits("beefy", INDEX + NEW_HIT, now=LATER + 86401)) == []


def test_av_hits_counted_per_mode_in_24h():
    _tmp_dirs()
    _hits("beefy", INDEX, now=LATER - 600)
    samples = _hits("beefy", INDEX + NEW_HIT)
    counts = {s[1]["mode"]: s[2] for s in samples if s[0] == "clamav_quarantine_hits_24h"}
    assert counts == {"scan": 0, "hook": 0, "queue": 1}


def test_av_hits_after_the_cutoff_alert_even_on_the_first_run():
    # tower may first answer days after deployment: a real hit by then is not swallowed by the baseline.
    _tmp_dirs()
    assert len(_hit_series(_hits("tower", NEW_HIT))) == 1


def test_av_hits_restored_line_stops_alerting():
    _tmp_dirs()
    _hits("beefy", INDEX, now=LATER - 600)
    _hits("beefy", INDEX + NEW_HIT)
    restored = INDEX + NEW_HIT.rstrip("\n") + "\trestored 2026-10-27T11:00:00+01:00\n"
    assert _hit_series(_hits("beefy", restored, now=LATER + 60)) == []


def test_av_hits_series_capped_newest_first():
    _tmp_dirs()
    _hits("fastpi", "", now=LATER - 600)
    many = "".join(f"2026-10-27T09:{i:02d}:00+01:00\t/scan/r/dl/f{i}.exe\tSig\n" for i in range(30))
    series = _hit_series(_hits("fastpi", many))
    assert len(series) == security_scan.AV_HIT_LIMIT
    assert series[0][1]["file"] == "f29.exe"


def test_av_hits_missing_index_is_no_data():
    _tmp_dirs()
    try:
        _hits("tower", None)
        raise AssertionError("expected NoData")
    except NoData:
        pass


def test_av_hits_nightly_hit_is_mode_scan():
    _tmp_dirs()
    _hits("beefy", INDEX, now=LATER - 600)
    infected = "/scan/ssd-hot/torrents/complete/Some.Show.S01/Some.Show.S01E01.mkv\tWin.Trojan.X-1\n"
    assert _hit_series(_hits("beefy", INDEX + NEW_HIT, infected))[0][1]["mode"] == "scan"


# beefy's clamav-hook.py logs who quarantined a file (time, mode, title, path, signature) to clamav-hits.tsv.
HITS_LOG = "2026-10-27T10:00:00+01:00\thook\tSome Show S01 Pack\t/scan/ssd-hot/torrents/complete/Some.Show.S01/Some.Show.S01E01.mkv\tWin.Trojan.X-1\n"


def test_av_hits_mode_and_title_from_the_hook_log_beat_the_guess():
    _tmp_dirs()
    _hits("beefy", INDEX, now=LATER - 600)
    labels = _hit_series(_hits("beefy", INDEX + NEW_HIT, hits=HITS_LOG))[0][1]
    assert (labels["mode"], labels["title"]) == ("hook", "Some Show S01 Pack")


def test_av_hits_hook_log_counts_per_logged_mode():
    _tmp_dirs()
    _hits("beefy", INDEX, now=LATER - 600)
    samples = _hits("beefy", INDEX + NEW_HIT, hits=HITS_LOG)
    assert {s[1]["mode"]: s[2] for s in samples if s[0] == "clamav_quarantine_hits_24h"} == {"scan": 0, "hook": 1, "queue": 0}


def test_av_hits_log_line_of_another_hit_is_ignored():
    _tmp_dirs()
    _hits("beefy", INDEX, now=LATER - 600)
    other = HITS_LOG.replace("10:00:00", "09:59:59")
    labels = _hit_series(_hits("beefy", INDEX + NEW_HIT, hits=other))[0][1]
    assert (labels["mode"], labels["title"]) == ("queue", "Some.Show.S01")


def test_av_hits_empty_title_or_malformed_log_falls_back_to_the_guess():
    _tmp_dirs()
    _hits("beefy", INDEX, now=LATER - 600)
    log = HITS_LOG.replace("Some Show S01 Pack", "") + "garbage\n\tqueue\n"
    labels = _hit_series(_hits("beefy", INDEX + NEW_HIT, hits=log))[0][1]
    assert (labels["mode"], labels["title"]) == ("hook", "Some.Show.S01")


def test_av_hits_beefy_reads_the_hook_log_next_to_the_hook_metrics():
    assert security_scan.AV_PATHS["beefy"]["hits"] == "/var/lib/clamav-scan/textfile/clamav-hits.tsv"


# tower's scanner (HomeLab-Unraid-Tower boot/config/scripts/stacks/clamav/up.sh): STATE=/mnt/data/system/clamav/state, BASE=/mnt/data/appdata/clamav with textfile/ and quarantine/.
TOWER_UP_SH = Path.home() / "HomeLab-Unraid-Tower/boot/config/scripts/stacks/clamav/up.sh"


def test_av_tower_paths_are_where_up_sh_puts_them():
    assert security_scan.AV_PATHS["tower"] == {"prom": "/mnt/data/appdata/clamav/textfile/clamav.prom",
                                               "infected": "/mnt/data/system/clamav/state/last-infected.txt",
                                               "index": "/mnt/data/appdata/clamav/quarantine/index.txt"}


def test_av_tower_paths_match_the_tower_repo_when_it_is_cloned():
    if not TOWER_UP_SH.exists():
        return
    import re
    up = TOWER_UP_SH.read_text()
    var = {k: re.search(rf'^{k}="([^"]+)"', up, re.M).group(1) for k in ("BASE", "STATE")}
    assert '-v "${STATE}:/state"' in up and '-v "${BASE}/textfile:/textfile"' in up
    assert "-e QUARANTINE=/scan/appdata/clamav/quarantine" in up and "-v /mnt/data/appdata:/scan/appdata" in up
    paths = security_scan.AV_PATHS["tower"]
    assert paths["infected"] == var["STATE"] + "/last-infected.txt"
    assert paths["prom"] == var["BASE"] + "/textfile/clamav.prom"
    assert paths["index"] == "/mnt/data/appdata/clamav/quarantine/index.txt"


def test_fetch_nowake_skips_a_sleeping_host_without_touching_ssh():
    saved = security_scan.host_awake, security_scan.fetch_file
    calls = []
    security_scan.host_awake = lambda host: False
    security_scan.fetch_file = lambda *a, **k: calls.append((a, k))
    try:
        try:
            security_scan.fetch_nowake("beefy", "/x")
            raise AssertionError("expected NoData")
        except security_scan.NoData:
            pass
        assert calls == []
    finally:
        security_scan.host_awake, security_scan.fetch_file = saved


def test_fetch_nowake_reads_an_awake_host_without_waking_alias():
    saved = security_scan.host_awake, security_scan.fetch_file
    calls = []
    security_scan.host_awake = lambda host: True
    security_scan.fetch_file = lambda host, path, wake=True: calls.append((host, path, wake)) or "data"
    try:
        assert security_scan.fetch_nowake("beefy", "/x") == "data"
        assert calls == [("beefy", "/x", False)]
    finally:
        security_scan.host_awake, security_scan.fetch_file = saved


def test_fetch_nowake_reads_fastpi_locally_without_waker_check():
    saved = security_scan.host_awake, security_scan.fetch_file
    security_scan.host_awake = lambda host: (_ for _ in ()).throw(AssertionError("waker asked"))
    security_scan.fetch_file = lambda host, path, wake=True: "local"
    try:
        assert security_scan.fetch_nowake("fastpi", "/x") == "local"
    finally:
        security_scan.host_awake, security_scan.fetch_file = saved


def test_ssh_alias_never_wakes_when_asked_not_to():
    import datetime
    at = datetime.datetime(2026, 10, 27, 4, 20)
    assert security_scan.ssh_alias("beefy", at, wake=False) == "beefy-direct"
    assert security_scan.ssh_alias("tower", at, wake=False) == "tower-direct"


MEDIA_PROM = ('# HELP media_language_missing_since_timestamp_seconds x\n# TYPE media_language_missing_since_timestamp_seconds gauge\n'
              'media_language_missing_since_timestamp_seconds{app="radarr",failed="0",language="Swiss German",title="The Ring Thing (2004)"} 1792753017\n'
              '# TYPE media_language_missing_last_run_timestamp_seconds gauge\nmedia_language_missing_last_run_timestamp_seconds 1792771822\n')


def test_media_republishes_only_media_language_samples():
    d = _tmp_dirs()
    assert collect_media("beefy", lambda: MEDIA_PROM + "node_load1 3\nmedia_language_bad{x=\"1\"} nope\n") == []
    assert (d / "textfile" / "media_language_beefy.prom").read_text() == MEDIA_PROM


def test_media_without_waiting_titles_still_publishes_the_run():
    d = _tmp_dirs()
    run_only = "# TYPE media_language_missing_last_run_timestamp_seconds gauge\nmedia_language_missing_last_run_timestamp_seconds 1\n"
    collect_media("beefy", lambda: run_only)
    assert (d / "textfile" / "media_language_beefy.prom").read_text() == run_only


def test_media_missing_or_empty_file_is_no_data_and_keeps_old_file():
    d = _tmp_dirs()
    (d / "textfile" / "media_language_beefy.prom").write_text("old\n")
    for text in (None, "foo 1\n"):
        try:
            collect_media("beefy", lambda: text)
            raise AssertionError("expected NoData")
        except NoData:
            pass
    assert (d / "textfile" / "media_language_beefy.prom").read_text() == "old\n"


def test_guarded_no_data_is_neither_error_nor_unreachable():
    d = _tmp_dirs()
    def _raise():
        raise NoData("not there yet")
    security_scan.guarded("av-tower", _raise, host="tower")
    status = (d / "textfile" / "security_av_tower_status.prom").read_text()
    assert 'security_scan_errors{subject="av-tower"} 0' in status
    assert 'security_scan_host_unreachable{subject="av-tower"} 0' in status
    assert not (d / "textfile" / "security_av_tower.prom").exists()


# --- failed logins -----------------------------------------------------------

import calendar  # noqa: E402

NOW = calendar.timegm((2026, 10, 19, 20, 0, 0))   # 22:00 CEST

AUTH_LOG = """2026-10-19T21:47:53.452034+02:00 beefy sshd-session[1]: Invalid user admin from 203.0.113.9 port 4000
2026-10-19T21:47:55.000000+02:00 beefy sshd-session[1]: Failed password for invalid user admin from 203.0.113.9 port 4000 ssh2
2026-10-19T21:48:00.000000+02:00 beefy sshd-session[2]: pam_unix(sshd:auth): authentication failure; logname= uid=0 rhost=203.0.113.9
2026-10-19T21:49:00.000000+02:00 beefy sshd-session[3]: Accepted publickey for buntu from 192.168.1.2 port 1 ssh2
2026-10-19T21:50:00.000000+02:00 beefy sudo: pam_unix(sudo:auth): authentication failure; logname=buntu
2026-10-17T21:47:53.000000+02:00 beefy sshd-session[9]: Failed password for root from 203.0.113.9 port 4000 ssh2
"""


def test_failed_logins_counts_the_three_patterns_in_window():
    assert count_failed_logins(AUTH_LOG, NOW) == 3


def test_failed_logins_ignores_accepted_and_non_sshd_lines():
    assert count_failed_logins(AUTH_LOG.splitlines()[3] + "\n" + AUTH_LOG.splitlines()[4], NOW) == 0


def test_failed_logins_ignores_lines_older_than_24h():
    assert count_failed_logins(AUTH_LOG.splitlines()[5], NOW) == 0


def test_failed_logins_reads_journal_short_iso():
    line = "2026-10-19T21:00:01+0200 fastpi sshd[77]: Failed password for pi from 192.168.1.50 port 2 ssh2"
    assert count_failed_logins(line, NOW) == 1


def test_failed_logins_reads_classic_syslog_in_local_time():
    import time as _t
    stamp = _t.strftime("%b %d %H:%M:%S", _t.localtime(NOW - 3600))
    old = _t.strftime("%b %d %H:%M:%S", _t.localtime(NOW - 2 * 86400))
    text = (f"{stamp} Tower sshd-session[5]: Invalid user test from 192.168.1.60 port 3\n"
            f"{old} Tower sshd-session[5]: Invalid user test from 192.168.1.60 port 3\n")
    assert count_failed_logins(text, NOW) == 1


def test_failed_logins_syslog_year_rollover():
    # On 1 January a "Dec 31" line belongs to last year, not to a date eleven months ahead.
    import time as _t
    new_year = _t.mktime((2027, 1, 1, 0, 30, 0, 0, 0, -1))
    assert count_failed_logins("Dec 31 23:50:00 Tower sshd[1]: Invalid user x from 1.2.3.4", new_year) == 1


def test_failed_logins_skips_unparseable_lines():
    assert count_failed_logins("-- No entries --\nsshd Failed password garbage\n", NOW) == 0


# --- successful SSH logins and file integrity ---------------------------------

def _ts_for(iso: str) -> float:
    from datetime import datetime
    return datetime.fromisoformat(iso).timestamp()


def test_classify_source_lan_vpn_tunnel_other():
    assert classify_source("192.168.1.102") == "lan"
    assert classify_source("10.24.5.5") == "vpn"
    assert classify_source("172.24.255.5") == "other"
    assert classify_source("10.8.0.4") == "vpn"
    assert classify_source("172.20.0.2") == "tunnel"
    assert classify_source("203.0.113.7") == "other"
    assert classify_source("172.18.0.9") == "other"
    assert classify_source("fe80::1") == "other"
    assert classify_source("not-an-ip") == "other"


SSH_OK = """2026-10-23T09:00:00+0200 fastpi sshd-session[1]: Accepted publickey for pi from 192.168.1.102 port 5 ssh2: ED25519 SHA256:abc
2026-10-23T09:10:00+0200 fastpi sshd-session[2]: Accepted publickey for pi from 192.168.1.102 port 6 ssh2: ED25519 SHA256:abc
2026-10-23T10:00:00+0200 fastpi sshd-session[3]: Accepted publickey for deploy from 172.20.0.2 port 7 ssh2: ED25519 SHA256:def
2026-10-23T10:01:00+0200 fastpi sshd-session[4]: Failed password for pi from 192.168.1.5 port 8 ssh2
2026-10-21T10:01:00+0200 fastpi sshd-session[5]: Accepted publickey for pi from 1.2.3.4 port 8 ssh2: ED25519 SHA256:old
"""
SSH_NOW = _ts_for("2026-10-23T12:00:00+02:00")


def test_parse_ssh_logins_groups_by_user_and_class():
    assert parse_ssh_logins(SSH_OK, SSH_NOW) == {
        ("pi", "lan"): (2, _ts_for("2026-10-23T09:10:00+02:00")),
        ("deploy", "tunnel"): (1, _ts_for("2026-10-23T10:00:00+02:00")),
    }


def test_parse_ssh_logins_ignores_failures_and_old_lines():
    assert parse_ssh_logins("\n".join(SSH_OK.splitlines()[3:]), SSH_NOW) == {}


def test_parse_ssh_logins_counts_password_logins_too():
    line = "2026-10-23T11:00:00+0200 fastpi sshd[1]: Accepted password for pi from 8.8.8.8 port 1 ssh2"
    assert list(parse_ssh_logins(line, SSH_NOW)) == [("pi", "other")]


def test_hash_file_is_sha256_hex():
    import tempfile
    with tempfile.NamedTemporaryFile() as f:
        f.write(b"abc")
        f.flush()
        assert hash_file(Path(f.name)) == "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"


def test_integrity_diff_states():
    base = {"/a": "1", "/b": "2", "/gone": "3"}
    cur = {"/a": "1", "/b": "changed", "/new": "4"}
    assert integrity_diff(base, cur) == {"/a": "ok", "/b": "changed", "/new": "new", "/gone": "missing"}


def test_integrity_samples_export_only_a_hash_prefix():
    cur = {"/a": "f" * 64, "/b": "e" * 64}
    out = integrity_samples("fastpi", {"/a": "ok", "/b": "changed", "/gone": "missing"}, cur)
    changed = {l["path"]: v for n, l, v in out if n == "security_integrity_changed"}
    assert changed == {"/a": 0, "/b": 1, "/gone": 1}
    info = [l for n, l, v in out if n == "security_integrity_file_info"]
    assert {"host": "fastpi", "path": "/a", "sha256_prefix": "f" * 12} in info
    assert not any("f" * 13 in str(l) for _, l, _ in out)
    assert ("security_integrity_files", {"host": "fastpi"}, 2) in out


def test_integrity_targets_expands_globs():
    import tempfile
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "x").mkdir()
        (Path(d) / "x" / "k").write_text("1")
        (Path(d) / "y").write_text("2")
        got = integrity_targets([f"{d}/*/k", f"{d}/*/nope", f"{d}/y", f"{d}/missing"])
        assert got == sorted([f"{d}/x/k", f"{d}/y"])


# --- audit: rkhunter, chkrootkit, Lynis --------------------------------------

RKHUNTER = """Warning: The command '/usr/bin/lwp-request' has been replaced by a script: /usr/bin/lwp-request: Perl script text executable
Warning: The SSH configuration option 'PermitRootLogin' has not been set.
         The default value may be 'yes', to allow root access.
Warning: Suspicious file types found in /dev:
         /dev/shm/lttng-ust-wait-8: data
Warning: Hidden file found: /etc/.fstab: ASCII text
"""

CHKROOTKIT = """Checking `date'... INFECTED
WARNING: The following suspicious files and directories were found:
/usr/lib/debug/.build-id

WARNING: Possible Linux BPFDoor Malware installed:
/proc/1341/stack
chkproc: Warning: Possible LKM Trojan installed
"""


def test_rkhunter_one_finding_per_warning_line():
    assert parse_rkhunter(RKHUNTER) == [
        "Warning: The command '/usr/bin/lwp-request' has been replaced by a script: /usr/bin/lwp-request: Perl script text executable",
        "Warning: The SSH configuration option 'PermitRootLogin' has not been set.",
        "Warning: Suspicious file types found in /dev:",
        "Warning: Hidden file found: /etc/.fstab: ASCII text",
    ]


def test_rkhunter_clean_run_is_empty():
    assert parse_rkhunter("") == []


def test_chkrootkit_findings_are_headers_and_infected_lines_with_paths_only_for_file_lists():
    # /proc/<pid> paths change every run, so only the file-list headers carry their paths.
    assert parse_chkrootkit(CHKROOTKIT) == [
        "Checking `date'... INFECTED",
        "WARNING: The following suspicious files and directories were found: /usr/lib/debug/.build-id",
        "WARNING: Possible Linux BPFDoor Malware installed:",
        "chkproc: Warning: Possible LKM Trojan installed",
    ]


CHK_SCRATCH = """WARNING: Possible Linux.Xor.DDoS installed:
/tmp/beefy-boot-test.sh
/tmp/claude-1000/x/scratchpad/run.py

WARNING: The following suspicious PHP files were found:
/tmp/claude-1000/x/scratchpad/page.php

WARNING: output from chkwtmp:
deleted 3 entries 2025-01-01

WARNING: Output from ifpromisc:
eth0: PACKET SNIFFER(/usr/sbin/dhcpcd[512])
"""


def test_chkrootkit_detail_keeps_the_listed_paths_per_category():
    detail = parse_chkrootkit_detail(CHK_SCRATCH)
    assert detail[0] == ("WARNING: Possible Linux.Xor.DDoS installed:",
                         ["/tmp/beefy-boot-test.sh", "/tmp/claude-1000/x/scratchpad/run.py"])
    assert detail[2] == ("WARNING: output from chkwtmp:", ["deleted 3 entries 2025-01-01"])


def test_chkrootkit_scratch_files_alone_do_not_make_a_xor_or_php_finding():
    # Scratch scripts in /tmp/claude-* and /tmp/*.sh change daily and are not malware.
    assert parse_chkrootkit(CHK_SCRATCH) == [
        "WARNING: output from chkwtmp:",
        "WARNING: Output from ifpromisc:",
    ]


def test_chkrootkit_xor_finding_is_header_plus_each_path_not_ignored():
    text = "WARNING: Possible Linux.Xor.DDoS installed:\n/tmp/claude-1000/a.sh\n/var/tmp/evil\n"
    assert parse_chkrootkit(text) == ["WARNING: Possible Linux.Xor.DDoS installed: /var/tmp/evil"]


def test_chkrootkit_ignore_list_does_not_apply_to_other_categories():
    text = "WARNING: The following suspicious files and directories were found:\n/tmp/claude-1000/.x\n"
    assert parse_chkrootkit(text) == ["WARNING: The following suspicious files and directories were found: /tmp/claude-1000/.x"]


def test_chkrootkit_listed_finding_keeps_the_package_note_in_its_identity():
    text = "WARNING: The following suspicious files and directories were found:\n/usr/lib/x/.n [From Debian package: p]\n"
    assert parse_chkrootkit(text) == ["WARNING: The following suspicious files and directories were found: /usr/lib/x/.n [From Debian package: p]"]


def test_chkrootkit_other_headers_stay_header_only():
    text = "WARNING: Output from ifpromisc:\neth0: PACKET SNIFFER(/usr/sbin/dhcpcd[512])\n"
    assert parse_chkrootkit(text) == ["WARNING: Output from ifpromisc:"]


def test_chkrootkit_library_check_ffprobe_wrapper_is_ignored():
    p = "/tmp/systemd-private-0123abcd-library-check.service-Xy12/tmp/library-check.AbC123/ffprobe"
    text = f"WARNING: Possible Linux.Xor.DDoS installed:\n{p}\n"
    assert parse_chkrootkit(text) == []


def test_chkrootkit_library_check_ignore_is_only_for_that_shape():
    other = "/tmp/systemd-private-0123abcd-other.service-Xy12/tmp/library-check.AbC123/ffprobe"
    wrong = "/tmp/systemd-private-0123abcd-library-check.service-Xy12/tmp/library-check.AbC123/evil"
    text = f"WARNING: Possible Linux.Xor.DDoS installed:\n{other}\n{wrong}\n"
    assert parse_chkrootkit(text) == [f"WARNING: Possible Linux.Xor.DDoS installed: {other}",
                                      f"WARNING: Possible Linux.Xor.DDoS installed: {wrong}"]


def test_audit_new_path_under_an_accepted_header_is_a_new_warning():
    d = _tmp_dirs()
    hdr = "WARNING: Possible Linux.Xor.DDoS installed:\n"
    base = AUDIT_OUT.replace(CHKROOTKIT, hdr + "/var/tmp/known\n")
    audit_samples("beefy", base)
    same = audit_samples("beefy", base)
    assert _metric(same, "security_rootkit_warnings", host="beefy", tool="chkrootkit") == [0]
    more = AUDIT_OUT.replace(CHKROOTKIT, hdr + "/var/tmp/known\n/var/tmp/new\n")
    samples = audit_samples("beefy", more)
    assert _metric(samples, "security_rootkit_warnings", host="beefy", tool="chkrootkit") == [1]
    assert _metric(samples, "security_rootkit_new_fingerprint", host="beefy", tool="chkrootkit") != [0]
    rep = (d / "state" / "audit-beefy.txt").read_text()
    assert "        /var/tmp/new  <- NEW" in rep
    assert "        /var/tmp/known\n" in rep


def test_audit_header_only_baseline_does_not_accept_listed_paths():
    _tmp_dirs()
    hdr = "WARNING: Possible Linux.Xor.DDoS installed:"
    out = AUDIT_OUT.replace(CHKROOTKIT, hdr + "\n/var/tmp/evil\n")
    audit_samples("beefy", out)
    (security_scan.STATE / "audit-accepted-beefy-chkrootkit.txt").write_text(hdr + "\n")
    samples = audit_samples("beefy", out)
    assert _metric(samples, "security_rootkit_warnings", host="beefy", tool="chkrootkit") == [1]


def test_audit_report_lists_paths_under_each_finding():
    d = _tmp_dirs()
    audit_samples("fastpi", AUDIT_OUT.replace(CHKROOTKIT, CHK_SCRATCH))
    rep = (d / "state" / "audit-fastpi.txt").read_text()
    assert "        /tmp/claude-1000/x/scratchpad/page.php" in rep
    assert "ignored  WARNING: The following suspicious PHP files were found:" in rep


def test_new_findings_are_the_ones_not_accepted():
    assert new_findings(["a", "b", "c"], {"a", "c"}) == ["b"]
    assert new_findings(["a"], {"a", "gone"}) == []


def test_lynis_report_gives_index_and_warning_count():
    rep = "report_version=1.0\nhardening_index=64\nwarning[]=KRNL-5830|Reboot|-|-|\nwarning[]=DBS-1828|x|y|z|\nsuggestion[]=A|b|\n"
    assert parse_lynis_report(rep) == (64, 2)


def test_lynis_report_without_index_is_an_error():
    try:
        parse_lynis_report("warning[]=X|y|\n")
        raise AssertionError("expected ValueError")
    except ValueError:
        pass


def test_audit_output_splits_tool_sections_and_return_codes():
    text = ("### rkhunter\nWarning: x\n### rc 1\n"
            "### chkrootkit\n### rc 0\n"
            "### lynis\n### rc 0\nhardening_index=60\n")
    assert parse_audit_output(text) == {
        "rkhunter": ("Warning: x\n", 1),
        "chkrootkit": ("", 0),
        "lynis": ("hardening_index=60\n", 0),
    }


AUDIT_OUT = ("### rkhunter\n" + RKHUNTER + "### rc 1\n### chkrootkit\n" + CHKROOTKIT +
             "### rc 0\n### lynis\n### rc 0\nhardening_index=64\nwarning[]=KRNL-5830|Reboot|-|-|\n")


def _metric(samples, name, **labels):
    return [v for n, lab, v in samples if n == name and all(lab.get(k) == x for k, x in labels.items())]


def test_audit_first_run_accepts_current_findings_as_baseline():
    d = _tmp_dirs()
    samples = audit_samples("beefy", AUDIT_OUT)
    assert _metric(samples, "security_rootkit_warnings", host="beefy", tool="rkhunter") == [0]
    assert _metric(samples, "security_rootkit_findings", host="beefy", tool="rkhunter") == [4]
    assert _metric(samples, "security_rootkit_findings", host="beefy", tool="chkrootkit") == [4]
    assert _metric(samples, "security_lynis_hardening_index", host="beefy") == [64]
    assert _metric(samples, "security_lynis_warnings", host="beefy") == [1]
    assert (d / "state" / "audit-accepted-beefy-rkhunter.txt").exists()


def test_audit_later_run_counts_only_new_findings():
    d = _tmp_dirs()
    audit_samples("beefy", AUDIT_OUT)
    out = AUDIT_OUT.replace("### rc 0\n### lynis", "Checking `ls'... INFECTED\n### rc 0\n### lynis")
    samples = audit_samples("beefy", out)
    assert _metric(samples, "security_rootkit_warnings", host="beefy", tool="chkrootkit") == [1]
    assert _metric(samples, "security_rootkit_warnings", host="beefy", tool="rkhunter") == [0]
    assert "NEW      Checking `ls'... INFECTED" in (d / "state" / "audit-beefy.txt").read_text()


def test_audit_fingerprint_follows_the_set_of_new_findings():
    _tmp_dirs()
    first = audit_samples("beefy", AUDIT_OUT)
    assert _metric(first, "security_rootkit_new_fingerprint", host="beefy", tool="chkrootkit") == [0]
    one = AUDIT_OUT.replace("### rc 0\n### lynis", "Checking `ls'... INFECTED\n### rc 0\n### lynis")
    other = AUDIT_OUT.replace("### rc 0\n### lynis", "Checking `ps'... INFECTED\n### rc 0\n### lynis")
    fp_one = _metric(audit_samples("beefy", one), "security_rootkit_new_fingerprint", host="beefy", tool="chkrootkit")
    fp_again = _metric(audit_samples("beefy", one), "security_rootkit_new_fingerprint", host="beefy", tool="chkrootkit")
    fp_other = _metric(audit_samples("beefy", other), "security_rootkit_new_fingerprint", host="beefy", tool="chkrootkit")
    assert fp_one == fp_again and fp_one != [0]
    assert fp_other != fp_one
    assert 0 < fp_one[0] < 2 ** 32


def test_audit_tool_failure_raises():
    _tmp_dirs()
    try:
        audit_samples("beefy", AUDIT_OUT.replace("### rc 1", "### rc 127"))
        raise AssertionError("expected RuntimeError")
    except RuntimeError:
        pass


# --- Unraid OS / plugin updates ----------------------------------------------

UNRAID_OUT = """version="7.3.2"
### plugins
/var/log/plugins/community.applications.plg:<!ENTITY version   "2026.07.21">
/var/log/plugins/fix.common.problems.plg:<!ENTITY version "2026.05.16">
/var/log/plugins/tips.and.tweaks.plg:<!ENTITY version\t"2025.03.06">
/var/log/plugins/unRAIDServer.plg:<!ENTITY version   "7.3.2">
/var/log/plugins/user.scripts.plg:<!ENTITY version "2025.06.21">
/tmp/plugins/community.applications.plg:<!ENTITY version   "2026.07.21">
/tmp/plugins/fix.common.problems.plg:<!ENTITY version   "2026.10.12">
/tmp/plugins/tips.and.tweaks.plg:<!ENTITY version\t"2025.03.06">
### os
{
  "version": "7.3.3",
  "name": "Unraid 7.3.3",
  "isNewer": true,
  "isEligible": true
}
"""


def test_unraid_check_reads_os_and_plugin_versions():
    r = parse_unraid_check(UNRAID_OUT)
    assert r["os"] == ("7.3.2", "7.3.3", True)
    assert r["plugins"] == {
        "community.applications": ("2026.07.21", "2026.07.21"),
        "fix.common.problems": ("2026.05.16", "2026.10.12"),
        "tips.and.tweaks": ("2025.03.06", "2025.03.06"),
        "user.scripts": ("2025.06.21", None),
    }


def test_unraid_os_plugin_is_not_a_plugin_update():
    assert "unRAIDServer" not in parse_unraid_check(UNRAID_OUT)["plugins"]


def test_unraid_samples_flag_only_newer_versions():
    samples = unraid_samples(parse_unraid_check(UNRAID_OUT))
    assert ("security_unraid_os_update", {"installed": "7.3.2", "available": "7.3.3"}, 1) in samples
    assert ("security_unraid_plugin_update", {"plugin": "fix.common.problems"}, 1) in samples
    assert ("security_unraid_plugin_update", {"plugin": "community.applications"}, 0) in samples
    assert ("security_unraid_plugin_update", {"plugin": "user.scripts"}, 0) in samples


def test_unraid_os_current_has_available_equal_installed():
    out = UNRAID_OUT.replace('"isNewer": true', '"isNewer": false').replace('"version": "7.3.3"', '"version": "7.3.2"')
    samples = unraid_samples(parse_unraid_check(out))
    assert ("security_unraid_os_update", {"installed": "7.3.2", "available": "7.3.2"}, 0) in samples


def test_unraid_check_error_response_raises():
    try:
        parse_unraid_check(UNRAID_OUT.split("### os")[0] + '### os\n{"error": "Could not resolve host"}\n')
        raise AssertionError("expected RuntimeError")
    except RuntimeError:
        pass


# --- Cup per-server image updates --------------------------------------------

def _img(server, ref, result):
    return {"server": server, "reference": ref, "result": result}


CUP = {"images": [
    _img("beefy", "lscr.io/linuxserver/qbittorrent:5.2.4", {"error": None, "has_update": True,
         "info": {"type": "version", "version_update_type": "major"}}),
    _img(None, "caddy:2.10-alpine", {"error": None, "has_update": True,
         "info": {"type": "version", "version_update_type": "minor"}}),
    _img(None, "traefik:latest", {"error": None, "has_update": True, "info": {"type": "digest"}}),
    _img(None, "postgres:16", {"error": None, "has_update": False, "info": None}),
    _img(None, "wg-easy:rollback-v14", {"error": "Unauthorized", "has_update": None, "info": None}),
    _img("tower", "ghcr.io/sergi0g/cup:v3.5.1", {"error": None, "has_update": False, "info": None}),
]}


def test_cup_counts_updates_per_server_and_type():
    hosts, _ = parse_cup(CUP)
    assert hosts["fastpi"] == {"all": 2, "major": 0, "minor": 1, "patch": 0, "digest": 1, "unknown": 1, "unused": 0}
    assert hosts["beefy"] == {"all": 1, "major": 1, "minor": 0, "patch": 0, "digest": 0, "unknown": 0, "unused": 0}
    assert hosts["tower"]["all"] == 0


def test_cup_lists_each_image_with_an_update():
    _, info = parse_cup(CUP)
    assert sorted(info) == [
        ("beefy", "lscr.io/linuxserver/qbittorrent:5.2.4", "major"),
        ("fastpi", "caddy:2.10-alpine", "minor"),
        ("fastpi", "traefik:latest", "digest"),
    ]


def test_cup_counts_only_images_a_container_uses_and_unused_ones_apart():
    def img(ref, use, res):
        return dict(_img(None, ref, res), in_use=use)
    hosts, info = parse_cup({"images": [
        img("caddy:alpine", True, {"has_update": True, "info": {"type": "digest"}}),
        img("traefik:v3.7.15", False, {"has_update": True, "info": {"type": "version", "version_update_type": "patch"}}),
        img("python:3.11-alpine", False, {"has_update": True, "info": {"type": "version", "version_update_type": "minor"}}),
        img("old:rollback", False, {"has_update": None, "info": None}),
        img("alpine:3", False, {"has_update": False, "info": None})]})
    assert hosts["fastpi"] == {"all": 1, "major": 0, "minor": 0, "patch": 0, "digest": 1, "unknown": 0, "unused": 2}
    assert info == [("fastpi", "caddy:alpine", "digest")]


def test_cup_server_missing_from_json_is_absent_not_zero():
    # A host asleep at Cup's refresh is left out of the JSON; zero would claim it is up to date.
    hosts, _ = parse_cup({"images": [i for i in CUP["images"] if i["server"] != "tower"]})
    assert "tower" not in hosts


def test_cup_same_reference_on_two_hosts_counts_on_both():
    hosts, info = parse_cup({"images": [
        _img(None, "alpine/socat:latest", {"has_update": True, "info": {"type": "digest"}}),
        _img("beefy", "alpine/socat:latest", {"has_update": True, "info": {"type": "digest"}})]})
    assert hosts["fastpi"]["digest"] == 1 and hosts["beefy"]["digest"] == 1
    assert len(info) == 2



# --- images: lists first, Trivy afterwards -----------------------------------

def test_image_lists_of_all_hosts_are_read_before_any_scan():
    # beefy powers off around 04:26: its list (ssh) must be in hand before the long Trivy part starts.
    calls = []
    def lister(h):
        calls.append(("list", h))
        return [f"{h}-img"]
    def scan(h, images):
        calls.append(("scan", h, tuple(images)))
    scan_all_images(("fastpi", "beefy", "tower"), lister, scan)
    assert [c[0] for c in calls] == ["list", "list", "list", "scan", "scan", "scan"]
    assert ("scan", "beefy", ("beefy-img",)) in calls


def test_image_list_failure_reaches_that_hosts_scan_only():
    got = {}
    def lister(h):
        if h == "tower":
            raise RuntimeError("tower asleep")
        return [h]
    def scan(h, images):
        got[h] = images
    scan_all_images(("fastpi", "tower"), lister, scan)
    assert got["fastpi"] == ["fastpi"]
    assert isinstance(got["tower"], RuntimeError)


def test_beefy_and_tower_are_scanned_from_fastpi():
    # Trivy for these runs on fastpi against the registry: no ssh after the list is read.
    assert set(security_scan.REMOTE_SCAN_HOSTS) == {"beefy", "tower"}


def test_remote_docker_needs_sudo_on_beefy_only():
    # buntu is not in beefy's docker group (2026-10-23); tower's ssh user is root.
    assert security_scan.docker_cmd("beefy") == "sudo docker"
    assert security_scan.docker_cmd("tower") == "docker"


def test_image_without_repo_digest_is_local_only():
    assert image_only_local("clamav-local:latest")
    assert not image_only_local("lscr.io/linuxserver/radarr@sha256:ea68")


def test_registry_refusal_means_local_only():
    # clamav-local carries a repo digest but exists in no registry: Docker Hub answers UNAUTHORIZED.
    err = "clamav-local/manifests/sha256:a06: UNAUTHORIZED: authentication required; [map[Action:pull Name:library/clamav-local]]"
    assert image_only_local("clamav-local@sha256:a06", err)
    assert image_only_local("x@sha256:1", "MANIFEST_UNKNOWN: manifest unknown")
    assert image_only_local("x@sha256:1", "NAME_UNKNOWN: repository name not known to registry")


def test_other_trivy_failures_stay_unscannable():
    assert not image_only_local("x@sha256:1", "context deadline exceeded")
    assert not image_only_local("x@sha256:1", "")

def test_cup_missing_host_asleep_is_skipped():
    r = cup_missing_reason("tower", {"tower": False})
    assert r.startswith("tower not reachable") and "skipped" in r


def test_cup_missing_host_awake_names_the_agent():
    r = cup_missing_reason("beefy", {"beefy": True})
    assert r.startswith("beefy") and "agent" in r and "skipped" not in r


def test_cup_missing_fastpi_has_no_awake_entry():
    assert "agent" in cup_missing_reason("fastpi", {"beefy": False})


# --- local images: base images from Dockerfiles ----------------------------

def test_dockerfile_bases_plain_and_aliased():
    text = "FROM golang:1.25-alpine AS build\nRUN x\nFROM alpine:3.20\nCOPY --from=build /a /a\n"
    assert dockerfile_bases(text) == ["golang:1.25-alpine", "alpine:3.20"]


def test_dockerfile_bases_skip_scratch_stage_refs_and_variables():
    text = "FROM --platform=linux/amd64 python:3.13-alpine AS base\nFROM base AS build\nFROM scratch\nFROM ${IMG}\n"
    assert dockerfile_bases(text) == ["python:3.13-alpine"]


def test_dockerfile_bases_keep_digest_pin_and_dedupe():
    text = "FROM ghcr.io/linuxserver/mods@sha256:693f AS opencl\nfrom lscr.io/linuxserver/jellyfin:12.2\nFROM lscr.io/linuxserver/jellyfin:12.2\n"
    assert dockerfile_bases(text) == ["ghcr.io/linuxserver/mods@sha256:693f", "lscr.io/linuxserver/jellyfin:12.2"]


def test_parse_local_bases_maps_image_to_bases():
    out = "## clamav-local:latest\nFROM alpine:latest\n## app-helper:local\nFROM docker.io/library/python:3.13-alpine\n## orphan:local\n"
    assert parse_local_bases(out) == {
        "clamav-local:latest": ["alpine:latest"],
        "app-helper:local": ["docker.io/library/python:3.13-alpine"],
    }


# --- code scan: image references from the repo -----------------------------

def test_parse_env_ignores_comments_and_quotes():
    assert parse_env("# c\nA=1\nB='x y'\nexport C=\"z\"\n\nbad line\n") == {"A": "1", "B": "x y", "C": "z"}


def test_resolve_vars_defaults_and_required():
    env = {"TAG": "v1", "EMPTY": ""}
    assert resolve_vars("img:${TAG}", env) == "img:v1"
    assert resolve_vars("${IMG:-ghcr.io/a/b}:${TAG:?set TAG}", env) == "ghcr.io/a/b:v1"
    assert resolve_vars("x:${EMPTY:-d}", env) == "x:d"
    assert resolve_vars("x:$TAG", env) == "x:v1"
    assert resolve_vars("x:${MISSING}", env) is None
    assert resolve_vars("x:${MISSING:?set it}", env) is None


def test_compose_images_skips_built_services_and_comments():
    text = (
        "services:\n"
        "# #### banner\n"
        "  web:\n"
        "    image: caddy:${CADDY_TAG}   # pinned\n"
        "  app:\n"
        "    build: .\n"
        "    image: app:local\n"
        "  db:\n"
        "    # image: old:1\n"
        "    image: \"postgres:18-alpine\"\n"
        "networks:\n"
        "  default:\n"
    )
    assert compose_images(text, {"CADDY_TAG": "2.11-alpine"}) == (["caddy:2.11-alpine", "postgres:18-alpine"], 0)


def test_compose_images_counts_unresolved():
    assert compose_images("services:\n  a:\n    image: x:${NOPE}\n", {}) == ([], 1)


def test_trivy_image_is_pinned_by_digest_everywhere():
    import re
    assert re.fullmatch(r"aquasec/trivy:\d+\.\d+\.\d+@sha256:[0-9a-f]{64}", security_scan.TRIVY_IMAGE)
    for host in security_scan.TRIVY_HOSTS:
        assert security_scan.TRIVY_IMAGE in security_scan._trivy_cmd(host, ["x"], attach_proxy=False)
    assert security_scan.TRIVY_IMAGE in security_scan._trivy_cmd("beefy", ["x"], attach_proxy=False)
    assert ":latest" not in " ".join(security_scan._trivy_cmd("fastpi", ["x"], attach_proxy=True))
    assert "aquasec/trivy:latest" not in Path(security_scan.__file__).read_text()


def test_code_image_refs_uses_env_then_example_and_dockerfile_bases():
    files = {
        "Docker/A/docker-compose.yaml": "services:\n  a:\n    image: a/b:${T}\n",
        "Docker/A/.env": "T=1.2\n",
        "Docker/A/.env.example": "T=9.9\n",
        "Docker/B/docker-compose.yaml": "services:\n  b:\n    image: c:${T}\n",
        "Docker/B/.env.example": "T=3\n",
        "Docker/B/Dockerfile": "FROM python:3.13-alpine AS build\nFROM build\n",
        "Docker/C/docker-compose.yaml": "services:\n  c1:\n    build: ./c\n    image: c-local:latest\n  c2:\n    image: c-local:latest\n",
        "Docker/C/d/Dockerfile": "FROM c-local:latest\n",
        "Docker/_Deprecated/X/docker-compose.yaml": "services:\n  x:\n    image: old:1\n",
        "Docker/docker-compose.yaml": "services:\n  s:\n    image: sample/image:latest\n",
    }
    refs, unresolved = code_image_refs(files)
    assert refs == ["a/b:1.2", "c:3", "python:3.13-alpine"] and unresolved == 0


def _report(*vulns):
    return {"Results": [{"Target": "t", "Vulnerabilities": [
        {"VulnerabilityID": i, "PkgName": p, "Severity": s, "FixedVersion": f} for i, p, s, f in vulns]}]}


def test_fixable_findings_only_critical_high_with_fix():
    r = _report(("CVE-1", "openssl", "CRITICAL", "3.1"), ("CVE-2", "zlib", "HIGH", ""),
                ("CVE-3", "curl", "MEDIUM", "8"), ("CVE-4", "glibc", "HIGH", "2.40"))
    assert fixable_findings(r) == {("CVE-1", "openssl", "CRITICAL"), ("CVE-4", "glibc", "HIGH")}


def test_diff_findings_first_run_is_baseline():
    seen, new = diff_findings(None, {"img|CVE-1|openssl": "CRITICAL"}, now=100)
    assert new == [] and seen == {"img|CVE-1|openssl": {"severity": "CRITICAL", "first_seen": 0}}


def test_diff_findings_new_then_known_and_pruned():
    seen = {"img|CVE-1|openssl": {"severity": "CRITICAL", "first_seen": 0},
            "gone|CVE-9|x": {"severity": "HIGH", "first_seen": 0}}
    seen2, new = diff_findings(seen, {"img|CVE-1|openssl": "CRITICAL", "img|CVE-5|curl": "HIGH"}, now=500)
    assert new == ["img|CVE-5|curl"]
    assert seen2 == {"img|CVE-1|openssl": {"severity": "CRITICAL", "first_seen": 0},
                     "img|CVE-5|curl": {"severity": "HIGH", "first_seen": 500}}
    assert diff_findings(seen2, {"img|CVE-1|openssl": "CRITICAL", "img|CVE-5|curl": "HIGH"}, now=900)[1] == []


def test_diff_findings_keeps_images_not_scanned_this_run():
    seen = {"down|CVE-1|x": {"severity": "HIGH", "first_seen": 0}}
    seen2, new = diff_findings(seen, {}, now=5, scanned={"other"})
    assert seen2 == seen and new == []
    assert diff_findings(seen, {}, now=5, scanned={"down"})[0] == {}


def test_baseline_new_images_accepts_the_backlog_of_an_image_new_to_the_scan():
    seen = {"old|CVE-1|a": {"severity": "HIGH", "first_seen": 0}}
    current = {"old|CVE-1|a": "HIGH", "old|CVE-2|b": "HIGH", "fresh|CVE-3|c": "CRITICAL"}
    out = baseline_new_images(seen, current, known={"old"})
    assert out == {"old|CVE-1|a": {"severity": "HIGH", "first_seen": 0},
                   "fresh|CVE-3|c": {"severity": "CRITICAL", "first_seen": 0}}
    assert diff_findings(out, current, now=7)[1] == ["old|CVE-2|b"]
    assert baseline_new_images(None, current, known=set()) is None


def test_new_vuln_samples_window_and_cap():
    seen = {f"img|CVE-{i}|p": {"severity": "HIGH", "first_seen": 1000 + i} for i in range(30)}
    seen["old|CVE-0|q"] = {"severity": "CRITICAL", "first_seen": 0}
    out = new_vuln_samples("code-fastpi", seen, now=1000 + 86400 + 4, cap=20)
    total = [s for s in out if s[0] == "security_new_vulns"]
    info = [s for s in out if s[0] == "security_new_vuln_info"]
    assert total == [("security_new_vulns", {"scope": "code-fastpi"}, 25)]
    assert len(info) == 20 and info[0][1] == {"scope": "code-fastpi", "image": "img", "id": "CVE-29", "pkg": "p", "severity": "HIGH"}


def test_sbom_refresh_order_missing_first_then_oldest_stale():
    index = {"a": 0, "b": 100, "c": 90000}
    assert sbom_refresh_order(["a", "b", "c", "d"], index, now=90000, max_age=86400, budget=2) == ["d", "a"]
    assert sbom_refresh_order(["c"], index, now=90000, max_age=86400, budget=4) == []


def test_refresh_sboms_marks_registry_missing_ref_local_not_failed():
    import contextlib, io, subprocess, tempfile
    saved = (security_scan._trivy_mounted, security_scan.SBOM_DIR)
    try:
        security_scan.SBOM_DIR = Path(tempfile.mkdtemp())
        atexit.register(shutil.rmtree, security_scan.SBOM_DIR, True)
        security_scan._trivy_mounted = lambda *a, **k: subprocess.CompletedProcess(a, 1, "", "UNAUTHORIZED: authentication required")
        index, err = {}, io.StringIO()
        with contextlib.redirect_stderr(err):
            security_scan.refresh_sboms("linux/arm64", ["stonks:latest"], index)
        assert index["linux/arm64|stonks:latest"]["local"] is True
        assert "sbom failed" not in err.getvalue() and "local-only" in err.getvalue()
    finally:
        security_scan._trivy_mounted, security_scan.SBOM_DIR = saved

def test_ssh_alias_wakes_beefy_only_inside_its_window():
    import datetime as dt
    at = lambda h, m: dt.datetime(2026, 10, 24, h, m)
    assert security_scan.ssh_alias("beefy", at(4, 20)) == "beefy"
    assert security_scan.ssh_alias("beefy", at(5, 40)) == "beefy-direct"
    assert security_scan.ssh_alias("beefy", at(3, 59)) == "beefy-direct"
    assert security_scan.ssh_alias("tower", at(4, 20)) == "tower-direct"
    assert security_scan.ssh_alias("fastpi", at(5, 40)) == "fastpi"

UPDATES_PROM = ('# HELP auto_update_result x\n# TYPE auto_update_result gauge\n'
                'auto_update_result{host="beefy",project="Cup-Agent",tier="auto",ref="alpine/socat:latest",result="updated",from="a",to="b"} 1\n'
                '# HELP auto_update_omitted y\n# TYPE auto_update_omitted gauge\nauto_update_omitted{host="beefy"} 0\n'
                '# TYPE auto_update_last_run_timestamp_seconds gauge\nauto_update_last_run_timestamp_seconds{host="beefy"} 1792771822\n')


def test_updates_republishes_only_this_hosts_samples_without_help():
    d = _tmp_dirs()
    foreign = 'auto_update_result{host="fastpi",project="X",result="updated"} 1\nauto_update_omitted 3\nnode_load1 2\n'
    assert collect_updates("beefy", lambda: UPDATES_PROM + foreign) == []
    out = (d / "textfile" / "auto_update_beefy.prom").read_text()
    assert "# HELP" not in out and 'host="fastpi"' not in out and "auto_update_omitted 3" not in out and "node_load1" not in out
    assert 'auto_update_result{host="beefy",project="Cup-Agent"' in out
    assert 'auto_update_omitted{host="beefy"} 0' in out and 'auto_update_last_run_timestamp_seconds{host="beefy"} 1792771822' in out
    assert out.count("# TYPE auto_update_result gauge") == 1


def test_updates_republishes_rebuild_local_under_its_own_name():
    d = _tmp_dirs()
    prom = ('# TYPE rebuild_local_result gauge\nrebuild_local_result{host="beefy",project="Antivirus",result="unchanged",reason=""} 1\n'
            'rebuild_local_result{host="fastpi",project="X",result="updated",reason=""} 1\nauto_update_omitted{host="beefy"} 0\n')
    assert collect_updates("beefy", lambda: prom, "rebuild_local") == []
    out = (d / "textfile" / "rebuild_local_beefy.prom").read_text()
    assert 'project="Antivirus"' in out and 'host="fastpi"' not in out and "auto_update_" not in out


def test_updates_republishes_container_image_stale_under_its_own_name():
    d = _tmp_dirs()
    prom = ('# TYPE container_image_stale gauge\n'
            'container_image_stale{host="beefy",project="jellyfin",service="popular",container="jellyfin-popular",image="python:3.15.2-alpine3.24",running="a",tag="b",dir="/x"} 1\n'
            'container_image_stale{host="fastpi",project="x",container="x",image="y"} 1\n'
            '# TYPE container_image_stale_containers gauge\ncontainer_image_stale_containers{host="beefy"} 1\n'
            '# TYPE container_image_stale_last_run_timestamp_seconds gauge\ncontainer_image_stale_last_run_timestamp_seconds{host="beefy"} 5\n')
    assert collect_updates("beefy", lambda: prom, "container_image_stale") == []
    out = (d / "textfile" / "container_image_stale_beefy.prom").read_text()
    assert 'container="jellyfin-popular"' in out and 'host="fastpi"' not in out
    assert 'container_image_stale_containers{host="beefy"} 1' in out and 'container_image_stale_last_run_timestamp_seconds{host="beefy"} 5' in out
    assert security_scan.STALE_PATHS == {"beefy": "/var/lib/auto-update/textfile/container_image_stale.prom"}


def test_updates_missing_or_foreign_only_file_is_no_data_and_keeps_old_file():
    d = _tmp_dirs()
    (d / "textfile" / "auto_update_beefy.prom").write_text("old\n")
    for text in (None, "auto_update_omitted 1\n", 'auto_update_result{host="fastpi"} 1\n'):
        try:
            collect_updates("beefy", lambda: text)
            raise AssertionError("expected NoData")
        except NoData:
            pass
    assert (d / "textfile" / "auto_update_beefy.prom").read_text() == "old\n"


# --- Cup snapshots -----------------------------------------------------------

CUP_FULL = {"last_updated": "2026-10-25T09:38:45Z", "images": [
    {"server": None, "reference": "caddy:2.10", "in_use": True,
     "result": {"has_update": True, "info": {"type": "version", "version_update_type": "minor",
                                             "current_version": "2.10", "new_version": "2.11"}}},
    {"server": "beefy", "reference": "x:1", "in_use": False, "result": {"has_update": False, "info": None}},
]}


def test_cup_snapshot_rows_per_host_with_taken_at():
    from security_scan import cup_snapshots
    s = cup_snapshots(CUP_FULL)
    assert s["fastpi"]["taken_at"] == "2026-10-25T09:38:45Z"
    assert s["fastpi"]["images"] == [{"reference": "caddy:2.10", "in_use": True, "has_update": True, "type": "minor",
                                      "current": "2.10", "latest": "2.11"}]
    assert s["beefy"]["images"][0]["has_update"] is False and s["beefy"]["images"][0]["type"] == ""


def test_cup_snapshot_kept_when_host_missing_replaced_when_present():
    from security_scan import store_cup_snapshots
    d = _tmp_dirs()
    store_cup_snapshots(CUP_FULL)
    old = (d / "state" / "cup-snapshot-beefy.json").read_text()
    newer = {"last_updated": "2026-10-26T09:00:00Z", "images": [CUP_FULL["images"][0]]}
    present = store_cup_snapshots(newer)
    assert present == {"fastpi"}
    assert (d / "state" / "cup-snapshot-beefy.json").read_text() == old
    import json
    assert json.loads((d / "state" / "cup-snapshot-fastpi.json").read_text())["taken_at"] == "2026-10-26T09:00:00Z"


# --- Dependency-Track feed ------------------------------------------------------

def test_dt_project_name_is_host_and_repo_version_is_tag():
    from security_scan import dt_project
    assert dt_project("fastpi", "traefik:v3.7.16") == ("fastpi/traefik", "v3.7.16")
    assert dt_project("beefy", "docker.io/library/postgres:18.6-alpine") == ("beefy/postgres", "18.6-alpine")
    assert dt_project("fastpi", "ghcr.io/goauthentik/server:2026.8.1") == ("fastpi/goauthentik/server", "2026.8.1")
    assert dt_project("fastpi", "aquasec/trivy:0.75.0@sha256:" + "a" * 64) == ("fastpi/aquasec/trivy", "0.75.0")
    assert dt_project("beefy", "lscr.io/linuxserver/qbittorrent@sha256:0123456789abcdef" + "0" * 48) == ("beefy/linuxserver/qbittorrent", "sha256:0123456789ab")
    assert dt_project("fastpi", "localhost:5000/x:1") == ("fastpi/x", "1")
    assert dt_project("fastpi", "beefy-waker") == ("fastpi/beefy-waker", "latest")


def test_parse_image_lines_ref_digest_id():
    from security_scan import parse_image_lines
    text = "traefik:v3|traefik@sha256:aa|sha256:11\nwaker:local||sha256:22\n\n"
    assert parse_image_lines(text) == [
        {"ref": "traefik:v3", "digest": "traefik@sha256:aa", "id": "sha256:11"},
        {"ref": "waker:local", "digest": "", "id": "sha256:22"},
    ]


def test_dt_plan_local_host_keys_by_image_id():
    from security_scan import dt_plan
    imgs = [{"ref": "traefik:v3", "digest": "traefik@sha256:aa", "id": "sha256:11"},
            {"ref": "waker:local", "digest": "", "id": "sha256:22"}]
    plan, skipped = dt_plan("fastpi", imgs, {})
    assert plan == [("fastpi/traefik", "v3", "sha256:11", "traefik:v3"),
                    ("fastpi/waker", "local", "sha256:22", "waker:local")]
    assert skipped == []


def test_dt_plan_remote_host_keys_by_digest_and_falls_back_to_base_image():
    from security_scan import dt_plan
    imgs = [{"ref": "postgres:18", "digest": "postgres@sha256:aa", "id": "sha256:11"},
            {"ref": "jellyfin-local:latest", "digest": "", "id": "sha256:22"},
            {"ref": "mystery:1", "digest": "", "id": "sha256:33"},
            {"ref": "0123456789ab", "digest": "x/y@sha256:bb", "id": "sha256:44"}]
    plan, skipped = dt_plan("beefy", imgs, {"jellyfin-local": ["build:1", "jellyfin/jellyfin:10.11.2"]})
    assert plan == [
        ("beefy/postgres", "18", "postgres@sha256:aa", "postgres@sha256:aa"),
        ("beefy/jellyfin-local", "latest (base jellyfin/jellyfin:10.11.2)", "base:jellyfin/jellyfin:10.11.2", "jellyfin/jellyfin:10.11.2"),
        ("beefy/x/y", "sha256:bb", "x/y@sha256:bb", "x/y@sha256:bb"),
    ]
    assert skipped == ["mystery:1"]


def test_dt_os_project_from_os_release():
    from security_scan import dt_os_project
    assert dt_os_project("beefy", 'PRETTY_NAME="Ubuntu"\nID=ubuntu\nVERSION_ID="26.04"\n') == ("beefy/os", "ubuntu 26.04")


def test_dt_stale_only_projects_of_the_given_hosts_not_kept():
    from security_scan import dt_stale
    projects = [{"name": "fastpi", "version": None, "uuid": "p"},
                {"name": "fastpi/traefik", "version": "v3", "uuid": "a"},
                {"name": "fastpi/traefik", "version": "v2", "uuid": "b"},
                {"name": "beefy/postgres", "version": "17", "uuid": "c"},
                {"name": "other", "version": "1", "uuid": "d"}]
    assert [p["uuid"] for p in dt_stale(projects, {("fastpi/traefik", "v3")}, {"fastpi"})] == ["b"]


def test_dt_bom_payload_base64_with_parent_and_autocreate():
    import base64
    from security_scan import dt_bom_payload
    p = dt_bom_payload("fastpi/traefik", "v3", "parent-uuid", b'{"bomFormat":"CycloneDX"}')
    assert p["projectName"] == "fastpi/traefik" and p["projectVersion"] == "v3" and p["parentUUID"] == "parent-uuid"
    assert p["autoCreate"] is True and p["isLatest"] is True
    assert base64.b64decode(p["bom"]) == b'{"bomFormat":"CycloneDX"}'


class FakeDt:
    def __init__(self, projects):
        self.list, self.uploads, self.deleted, self.parents = projects, [], [], []

    def projects(self):
        return self.list

    def ensure_parent(self, name, projects):
        self.parents.append(name)
        return "parent-uuid"

    def upload(self, payload):
        assert payload["parentUUID"] == "parent-uuid"
        self.uploads.append((payload["projectName"], payload["projectVersion"]))

    def delete(self, uuid):
        self.deleted.append(uuid)


def test_collect_dt_uploads_changed_skips_unchanged_and_deletes_stale():
    import json
    from security_scan import collect_dt
    d = _tmp_dirs()
    (d / "state" / "dt-index.json").write_text(json.dumps({"fastpi/a|1": "k1", "fastpi/b|1": "old"}))
    dt = FakeDt([{"name": "fastpi/a", "version": "1", "uuid": "ua"}, {"name": "fastpi/b", "version": "1", "uuid": "ub"},
                 {"name": "fastpi/gone", "version": "1", "uuid": "ug"}, {"name": "beefy/x", "version": "1", "uuid": "ux"}])
    plan = [("fastpi/a", "1", "k1", "a:1"), ("fastpi/b", "1", "k2", "b:1"), ("fastpi/c", "1", "k3", "c:1"), ("fastpi/bad", "1", "k4", "bad:1")]
    built = []

    def sbom(key, src):
        built.append(src)
        return None if src == "bad:1" else b"{}"
    samples = collect_dt("fastpi", dt, plan, sbom, ("fastpi/os", "debian 12", "os-k", lambda: b"{}"))
    assert built == ["b:1", "c:1", "bad:1"]
    assert dt.uploads == [("fastpi/b", "1"), ("fastpi/c", "1"), ("fastpi/os", "debian 12")]
    assert dt.deleted == ["ug"] and dt.parents == ["fastpi"]
    assert ("security_dt_projects", {"host": "fastpi"}, 5) in samples
    assert ("security_dt_sbom_failed", {"host": "fastpi"}, 1) in samples
    idx = json.loads((d / "state" / "dt-index.json").read_text())
    assert idx["fastpi/b|1"] == "k2" and idx["fastpi/os|debian 12"] == "os-k" and "fastpi/bad|1" not in idx


def test_collect_dt_reuploads_when_project_vanished_from_dt():
    import json
    from security_scan import collect_dt
    d = _tmp_dirs()
    (d / "state" / "dt-index.json").write_text(json.dumps({"fastpi/a|1": "k1"}))
    dt = FakeDt([])
    collect_dt("fastpi", dt, [("fastpi/a", "1", "k1", "a:1")], lambda k, s: b"{}", None)
    assert dt.uploads == [("fastpi/a", "1")]


def test_trivy_sbom_cmd_own_cache_and_read_only_java_db_of_the_image_scan():
    from security_scan import _trivy_sbom_cmd
    cmd = _trivy_sbom_cmd(["image", "--image-src", "docker", "x:1"], socket_proxy=True)
    joined = " ".join(cmd)
    assert "/var/lib/security-scan/trivy-cache-dt:/root/.cache/trivy " in joined
    assert "/var/lib/security-scan/trivy-cache/java-db:/root/.cache/trivy/java-db:ro" in joined
    assert "--skip-java-db-update" in cmd and "--skip-db-update" in cmd and cmd[-1] == "x:1"
    assert "--network" in cmd and "--network" not in _trivy_sbom_cmd(["rootfs", "/rootfs"], rootfs=Path("/t"))

def test_dt_plan_digest_the_registry_refused_uses_the_base_image():
    from security_scan import dt_plan
    imgs = [{"ref": "clamav-local:latest", "digest": "clamav-local@sha256:cc", "id": "sha256:55"}]
    plan, _ = dt_plan("beefy", imgs, {"clamav-local": ["alpine:3.22"]}, local={"clamav-local@sha256:cc"})
    assert plan == [("beefy/clamav-local", "latest (base alpine:3.22)", "base:alpine:3.22", "alpine:3.22")]
    plan, _ = dt_plan("beefy", imgs, {"clamav-local": ["alpine:3.22"]})
    assert plan[0][2] == "clamav-local@sha256:cc"


def test_image_ref_drops_the_tag_of_a_digest_pinned_reference():
    from security_scan import image_ref
    assert image_ref("nginxinc/nginx-unprivileged:1.31.7-alpine@sha256:b5") == "nginxinc/nginx-unprivileged@sha256:b5"
    assert image_ref("localhost:5000/x:1@sha256:aa") == "localhost:5000/x@sha256:aa"
    assert image_ref("localhost:5000/x@sha256:aa") == "localhost:5000/x@sha256:aa"
    assert image_ref("traefik:v3") == "traefik:v3"


def test_running_refs_cmd_reads_the_full_reference_of_each_container():
    from security_scan import running_refs_cmd
    cmd = running_refs_cmd("sudo docker")
    assert "sudo docker ps -q" in cmd and "xargs -r sudo docker inspect" in cmd and "{{.Config.Image}}" in cmd and "sort -u" in cmd


def test_dt_plan_local_host_scans_a_digest_pinned_image_by_digest():
    from security_scan import dt_plan
    imgs = [{"ref": "nginxinc/nginx-unprivileged:1.31.7-alpine@sha256:b5", "digest": "nginxinc/nginx-unprivileged@sha256:b5", "id": "sha256:66"}]
    plan, _ = dt_plan("fastpi", imgs, {})
    assert plan == [("fastpi/nginxinc/nginx-unprivileged", "1.31.7-alpine", "sha256:66", "nginxinc/nginx-unprivileged@sha256:b5")]


def test_dt_host_uploads_the_base_in_the_same_run_when_the_registry_refuses_a_digest():
    import json
    from security_scan import dt_host
    d = _tmp_dirs()
    dt = FakeDt([])
    imgs = [{"ref": "jellyfin-local:12", "digest": "jellyfin-local@sha256:dd", "id": "sha256:77"}]
    built = []

    def sbom(key, src):
        built.append(src)
        if src == "jellyfin-local@sha256:dd":
            (d / "state" / "dt-local.json").write_text(json.dumps([key]))
            return None
        return b"{}"
    samples = dt_host("beefy", dt, imgs, {"jellyfin-local": ["lscr.io/linuxserver/jellyfin:12"]}, sbom, None)
    assert built == ["jellyfin-local@sha256:dd", "lscr.io/linuxserver/jellyfin:12"]
    assert dt.uploads == [("beefy/jellyfin-local", "12 (base lscr.io/linuxserver/jellyfin:12)")]
    assert ("security_dt_sbom_failed", {"host": "beefy"}, 0) in samples


def test_parse_os_dump_splits_files_and_drops_missing_ones():
    from security_scan import parse_os_dump
    text = "=== /etc/os-release\nID=ubuntu\n=== /etc/lsb-release\nDISTRIB_ID=Ubuntu\n=== /etc/missing\n=== /var/lib/dpkg/status\nPackage: a\n\nPackage: b\n"
    assert parse_os_dump(text) == {"etc/os-release": "ID=ubuntu\n", "etc/lsb-release": "DISTRIB_ID=Ubuntu\n",
                                   "var/lib/dpkg/status": "Package: a\n\nPackage: b\n"}


def _finding(purl, vid, state, detail="why", aliases=None, suppressed=True):
    f = {"component": {"purl": purl, "name": "x", "version": "1"},
         "vulnerability": {"vulnId": vid, "aliases": aliases or []}}
    if state:
        f["analysis"] = {"state": state, "isSuppressed": suppressed, "detail": detail}
    return f


def test_vex_statements_only_triage_decisions_with_purl():
    from security_scan import vex_statements
    st = vex_statements([
        _finding("pkg:deb/debian/a@1", "CVE-1", "NOT_AFFECTED", "not reachable"),
        _finding("pkg:deb/debian/b@1", "CVE-2", "FALSE_POSITIVE"),
        _finding("pkg:deb/debian/c@1", "CVE-3", "RESOLVED"),
        _finding("pkg:deb/debian/d@1", "CVE-4", "EXPLOITABLE"),
        _finding("pkg:deb/debian/e@1", "CVE-5", "IN_TRIAGE"),
        _finding("pkg:deb/debian/f@1", "CVE-6", None),
        _finding(None, "CVE-7", "NOT_AFFECTED"),
    ])
    got = {(s["vulnerability"]["name"], s["products"][0]["@id"], s["status"]) for s in st}
    assert got == {("CVE-1", "pkg:deb/debian/a@1", "not_affected"), ("CVE-2", "pkg:deb/debian/b@1", "not_affected"),
                   ("CVE-3", "pkg:deb/debian/c@1", "fixed")}
    assert all(s["justification"] for s in st if s["status"] == "not_affected")
    assert next(s for s in st if s["vulnerability"]["name"] == "CVE-1")["impact_statement"] == "not reachable"


def test_vex_statements_one_per_alias_id():
    from security_scan import vex_statements
    st = vex_statements([_finding("pkg:golang/x@1", "GHSA-1", "NOT_AFFECTED",
                                  aliases=[{"cveId": "CVE-9", "ghsaId": "GHSA-1"}, {"ghsaId": "GHSA-2"}])])
    assert sorted(s["vulnerability"]["name"] for s in st) == ["CVE-9", "GHSA-1", "GHSA-2"]


def test_build_openvex_document():
    from security_scan import build_openvex
    doc = build_openvex([{"vulnerability": {"name": "CVE-1"}}], 0)
    assert doc["@context"].startswith("https://openvex.dev/ns/") and doc["version"] == 1
    assert doc["timestamp"] == "1970-01-01T00:00:00Z" and doc["statements"] == [{"vulnerability": {"name": "CVE-1"}}]


class PagedFindingsDt:
    def __init__(self, total, header=True, cap=None):
        self.total, self.header, self.cap, self.paths = total, header, cap, []

    def _fetch(self, method, path, body=None, timeout=120):
        import urllib.parse
        self.paths.append(path)
        q = urllib.parse.parse_qs(urllib.parse.urlparse(path).query)
        size, num = int(q["pageSize"][0]), int(q["pageNumber"][0])
        size = min(size, self.cap) if self.cap else size
        rows = [{"n": i} for i in range(self.total)][(num - 1) * size:num * size]
        return rows, (self.total if self.header else None)


def _paged(total, **kw):
    from security_scan import DtClient
    c = DtClient("http://x", "k")
    fake = PagedFindingsDt(total, **kw)
    c._fetch = fake._fetch
    return c.findings("u"), fake


def test_findings_pages_through_all_results():
    out, fake = _paged(250, cap=100)
    assert len(out) == 250 and len(fake.paths) == 3
    assert all("suppressed=true" in p and "pageNumber=" in p for p in fake.paths)


def test_findings_without_total_header_stops_on_short_page():
    out, fake = _paged(250, header=False, cap=100)
    assert len(out) == 250


def test_findings_exact_multiple_and_empty():
    assert len(_paged(200, cap=100)[0]) == 200
    assert _paged(0)[0] == []


class FakeVexDt:
    def __init__(self, by_uuid, broken=()):
        self.by_uuid, self.broken = by_uuid, set(broken)

    def findings(self, uuid):
        if uuid in self.broken:
            raise OSError("boom")
        return self.by_uuid[uuid]


def test_export_dt_vex_writes_per_project_file_and_cleans_up():
    import json
    from security_scan import export_dt_vex, vex_dir, vex_filename
    d = _tmp_dirs()
    vex_dir().mkdir()
    (vex_dir() / vex_filename("fastpi/old", "1")).write_text("{}")
    projects = [{"name": "fastpi/a", "version": "1", "uuid": "ua"}, {"name": "fastpi/b", "version": "1", "uuid": "ub"},
                {"name": "fastpi", "uuid": "parent"}]
    dt = FakeVexDt({"ua": [_finding("pkg:deb/a@1", "CVE-1", "NOT_AFFECTED")], "ub": [_finding("pkg:deb/b@1", "CVE-2", "IN_TRIAGE")]})
    samples = export_dt_vex(dt, projects)
    doc = json.loads((vex_dir() / vex_filename("fastpi/a", "1")).read_text())
    assert doc["statements"][0]["vulnerability"]["name"] == "CVE-1"
    assert not (vex_dir() / vex_filename("fastpi/b", "1")).exists()
    assert not (vex_dir() / vex_filename("fastpi/old", "1")).exists()
    assert ("security_dt_vex_statements", {}, 1) in samples and ("security_dt_vex_projects", {}, 1) in samples


def test_export_dt_vex_keeps_cached_file_of_a_failing_project():
    from security_scan import export_dt_vex, vex_dir, vex_filename
    _tmp_dirs()
    vex_dir().mkdir()
    keep = vex_dir() / vex_filename("fastpi/a", "1")
    keep.write_text('{"cached": true}')
    export_dt_vex(FakeVexDt({}, broken={"ua"}), [{"name": "fastpi/a", "version": "1", "uuid": "ua"}])
    assert keep.read_text() == '{"cached": true}'


def test_export_dt_vex_revoked_decision_removes_file():
    from security_scan import export_dt_vex, vex_dir, vex_filename
    _tmp_dirs()
    vex_dir().mkdir()
    f = vex_dir() / vex_filename("fastpi/a", "1")
    f.write_text("{}")
    export_dt_vex(FakeVexDt({"ua": [_finding("pkg:deb/a@1", "CVE-1", "IN_TRIAGE")]}),
                  [{"name": "fastpi/a", "version": "1", "uuid": "ua"}])
    assert not f.exists()


def test_vex_args_no_decisions_no_flag_and_cache_used_when_dt_is_gone():
    from security_scan import vex_args, vex_dir, vex_filename
    _tmp_dirs()
    assert vex_args("fastpi", "grafana/grafana:13.2.4") == []
    vex_dir().mkdir()
    (vex_dir() / vex_filename("fastpi/grafana/grafana", "13.2.4")).write_text("{}")
    assert vex_args("fastpi", "docker.io/grafana/grafana:13.2.4") == ["--vex", "/vex/" + vex_filename("fastpi/grafana/grafana", "13.2.4")]
    assert vex_args("beefy", "grafana/grafana:13.2.4") == []


def test_vex_args_digest_ref_found_through_dt_index():
    import json
    from security_scan import vex_args, vex_dir, vex_filename
    d = _tmp_dirs()
    vex_dir().mkdir()
    (d / "state" / "dt-index.json").write_text(json.dumps({"beefy/linuxserver/radarr|6.1.0": "linuxserver/radarr@sha256:abc"}))
    (vex_dir() / vex_filename("beefy/linuxserver/radarr", "6.1.0")).write_text("{}")
    assert vex_args("beefy", "linuxserver/radarr@sha256:abc") == ["--vex", "/vex/" + vex_filename("beefy/linuxserver/radarr", "6.1.0")]


def test_trivy_cmd_mounts_vex_dir_read_only():
    from security_scan import _trivy_cmd
    for host in ("fastpi", "beefy"):
        assert any(a.endswith(":/vex:ro") for a in _trivy_cmd(host, ["image", "x"], attach_proxy=False))


def test_sbom_match_script_passes_vex_only_for_images_with_decisions():
    from security_scan import match_script, vex_dir, vex_filename
    _tmp_dirs()
    vex_dir().mkdir()
    (vex_dir() / vex_filename("fastpi/grafana/grafana", "13.2.4")).write_text("{}")
    script = match_script({"n1": "grafana/grafana:13.2.4", "n2": "caddy:2"}, "fastpi")
    assert script.count("--vex") == 1 and "/vex/" + vex_filename("fastpi/grafana/grafana", "13.2.4") in script


def test_cup_asof_samples_read_the_cached_snapshot_of_each_host():
    import json
    from security_scan import cup_asof_samples
    d = _tmp_dirs()
    (d / "state" / "cup-snapshot-beefy.json").write_text(json.dumps({"taken_at": "2026-10-25T18:15:51Z", "images": []}))
    (d / "state" / "cup-snapshot-tower.json").write_text(json.dumps({"taken_at": "garbage", "images": []}))
    out = cup_asof_samples(("fastpi", "beefy", "tower"))
    assert out == [("security_cup_snapshot_timestamp_seconds", {"host": "beefy"}, 1792952151.0)]


def test_cup_asof_publishes_per_host_file_without_touching_the_data_file():
    import json
    from security_scan import publish_cup_asof
    d = _tmp_dirs()
    (d / "textfile" / "security_cup_beefy.prom").write_text("keep\n")
    (d / "state" / "cup-snapshot-beefy.json").write_text(json.dumps({"taken_at": "2026-10-25T18:15:51Z", "images": []}))
    publish_cup_asof(("fastpi", "beefy"))
    text = (d / "textfile" / "security_cup_asof_beefy.prom").read_text()
    assert 'security_cup_snapshot_timestamp_seconds{host="beefy"} 1792952151' in text
    assert (d / "textfile" / "security_cup_beefy.prom").read_text() == "keep\n"
    assert not (d / "textfile" / "security_cup_asof_fastpi.prom").exists()



def _run_idle_pull(tmp_path, ssh_body):
    import os
    import subprocess
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir(exist_ok=True)
    (bin_dir / "ssh").write_text("#!/bin/sh\n" + ssh_body)
    (bin_dir / "ssh").chmod(0o755)
    dest = tmp_path / "beefy_idle.prom"
    env = {**os.environ, "PATH": f"{bin_dir}:{os.environ['PATH']}", "DEST": str(dest)}
    subprocess.run([str(Path(__file__).parent / "beefy-idle-pull.sh")], env=env, check=True)
    return dest


def test_idle_pull_publishes_valid_metrics():
    tmp_path = _tmp_dirs()
    dest = _run_idle_pull(tmp_path, 'echo \'beefy_idle_busy{reason="conns"} 1\'\n')
    assert 'beefy_idle_busy{reason="conns"} 1' in dest.read_text()
    assert [p.name for p in tmp_path.iterdir() if p.name not in ("bin", "textfile", "state")] == ["beefy_idle.prom"]


def test_idle_pull_removes_file_when_beefy_unreachable():
    tmp_path = _tmp_dirs()
    (tmp_path / "beefy_idle.prom").write_text("stale\n")
    dest = _run_idle_pull(tmp_path, "exit 255\n")
    assert not dest.exists()


def test_idle_pull_rejects_garbage():
    tmp_path = _tmp_dirs()
    (tmp_path / "beefy_idle.prom").write_text("stale\n")
    dest = _run_idle_pull(tmp_path, "echo hello\n")
    assert not dest.exists()


# beefy's download-integrity.py: counters per client in a textfile, one TSV line per corrupt file (time, client, title, path, reason).
DL_PROM = ('# TYPE download_integrity_corrupt_total counter\n'
           'download_integrity_corrupt_total{host="beefy",client="sabnzbd"} 2\n'
           'download_integrity_errors_total{host="beefy",client="sabnzbd"} 0\n')
DL_NOW = 1793000000.0


def _dl_line(age_s, title="Some Show S01", reason="8 MiB zero block"):
    import datetime
    t = datetime.datetime.fromtimestamp(DL_NOW - age_s).astimezone().isoformat(timespec="seconds")
    return f"{t}\tsabnzbd\t{title}\t/scan/complete/{title}/a.mkv\t{reason}\n"


def test_download_integrity_republishes_the_metrics_and_filters_foreign_lines():
    d = _tmp_dirs()
    files = {"dlprom": DL_PROM + "other_metric 1\n", "dlhits": ""}
    collect_download_integrity("beefy", lambda what: files[what], DL_NOW)
    out = (d / "textfile" / "download_integrity_beefy.prom").read_text()
    assert "download_integrity_corrupt_total" in out and "other_metric" not in out


def test_download_integrity_missing_metrics_file_is_no_data_and_keeps_the_old_one():
    d = _tmp_dirs()
    (d / "textfile" / "download_integrity_beefy.prom").write_text("old\n")
    try:
        collect_download_integrity("beefy", lambda what: None, DL_NOW)
        assert False, "NoData expected"
    except security_scan.NoData:
        pass
    assert (d / "textfile" / "download_integrity_beefy.prom").read_text() == "old\n"


def test_download_integrity_recent_hits_become_info_series_old_ones_drop():
    _tmp_dirs()
    files = {"dlprom": DL_PROM, "dlhits": _dl_line(3600) + _dl_line(90000, title="Old") + "garbage\n"}
    samples = collect_download_integrity("beefy", lambda what: files[what], DL_NOW)
    assert len(samples) == 1
    name, labels, value = samples[0]
    assert name == "download_integrity_hit_info"
    assert labels["title"] == "Some Show S01" and labels["client"] == "sabnzbd" and labels["file"] == "a.mkv"
    assert labels["reason"] == "8 MiB zero block" and labels["host"] == "beefy"
    assert abs(value - (DL_NOW - 3600)) < 1


def test_download_integrity_hit_list_is_capped_and_missing_hits_file_is_fine():
    _tmp_dirs()
    many = "".join(_dl_line(60 * i) for i in range(30))
    assert len(collect_download_integrity("beefy", lambda w: DL_PROM if w == "dlprom" else many, DL_NOW)) == 20
    assert collect_download_integrity("beefy", lambda w: DL_PROM if w == "dlprom" else None, DL_NOW) == []


# --- local images of remote hosts: exported once, scanned from the tar ------

def test_parse_built_images_reads_build_services_of_compose_files():
    from security_scan import parse_built_images
    text = ("## /srv/Antivirus/docker-compose.yaml\nservices:\n  clamav:\n    build: ./clamav\n    image: clamav-local:latest\n"
            "## /srv/Media/docker-compose.yaml\nservices:\n  radarr:\n    image: lscr.io/linuxserver/radarr:6\n"
            "  flaresolverr:\n    build: ./flaresolverr   # see Dockerfile\n    image: flaresolverr-local:v3.5.2\n")
    assert parse_built_images(text) == {"clamav-local:latest", "flaresolverr-local:v3.5.2"}


def test_local_builds_are_the_compose_built_images_and_those_without_digest():
    from security_scan import local_builds
    imgs = [{"ref": "flaresolverr-local:v3.5.2", "digest": "flaresolverr-local@sha256:c3", "id": "sha256:c3"},
            {"ref": "lscr.io/linuxserver/radarr@sha256:08", "digest": "lscr.io/linuxserver/radarr@sha256:08", "id": "sha256:08"},
            {"ref": "mystery:1", "digest": "", "id": "sha256:44"}]
    assert [i["ref"] for i in local_builds(imgs, {"flaresolverr-local:v3.5.2"})] == ["flaresolverr-local:v3.5.2", "mystery:1"]


def test_export_local_images_saves_once_per_id_and_drops_tars_no_longer_running():
    from security_scan import export_local_images
    d = _tmp_dirs()
    tars = d / "state" / "local-images" / "beefy"
    tars.mkdir(parents=True)
    (tars / "aa.tar").write_bytes(b"cached")
    (tars / "old.tar").write_bytes(b"gone")
    saved = []

    def save(host, ref, dest):
        saved.append((host, ref, dest.parent == tars, dest.name.endswith(".tar")))
        dest.write_bytes(b"tar")
        return True
    imgs = [{"ref": "a-local:1", "digest": "", "id": "sha256:aa"}, {"ref": "b-local:1", "digest": "", "id": "sha256:bb"}]
    got = export_local_images("beefy", imgs, save)
    assert got == {"sha256:aa": "beefy/aa.tar", "sha256:bb": "beefy/bb.tar"}
    assert [s[1] for s in saved] == ["b-local:1"] and all(s[2] for s in saved)
    assert sorted(p.name for p in tars.iterdir()) == ["aa.tar", "bb.tar"] and (tars / "aa.tar").read_bytes() == b"cached"


def test_export_local_images_failed_save_leaves_no_tar_and_no_entry():
    from security_scan import export_local_images
    d = _tmp_dirs()

    def save(host, ref, dest):
        dest.write_bytes(b"half")
        return False
    assert export_local_images("beefy", [{"ref": "a-local:1", "digest": "", "id": "sha256:aa"}], save) == {}
    assert list((d / "state" / "local-images" / "beefy").iterdir()) == []


def test_trivy_cmd_of_remote_hosts_mounts_the_exported_images_read_only():
    _tmp_dirs()
    cmd = security_scan._trivy_cmd("beefy", ["image", "x"], attach_proxy=False)
    assert f"{security_scan.STATE / 'local-images'}:/local-images:ro" in cmd


def _collect_with(trivy, tars, bases):
    import subprocess
    saved = (security_scan._trivy_run, security_scan.download_trivy_db)
    calls = []

    def fake(host, args, **kw):
        calls.append(args)
        return trivy(args) or subprocess.CompletedProcess(args, 1, "", "UNAUTHORIZED")
    security_scan._trivy_run, security_scan.download_trivy_db = fake, lambda host: None
    security_scan.LOCAL_TARS["beefy"] = tars
    security_scan.LOCAL_BASES["beefy"] = bases
    try:
        security_scan.collect_images("beefy", ["flaresolverr-local@sha256:c3"])
    finally:
        security_scan._trivy_run, security_scan.download_trivy_db = saved
        security_scan.LOCAL_TARS.pop("beefy", None)
        security_scan.LOCAL_BASES.pop("beefy", None)
    return calls, (security_scan.STATE / "image-cves-beefy.txt").read_text()


def test_collect_images_scans_the_exported_tar_of_a_local_image_not_its_base():
    import json
    import subprocess
    _tmp_dirs()
    rep = json.dumps(_report(("CVE-1", "chromium", "CRITICAL", "156")))
    calls, text = _collect_with(
        lambda a: subprocess.CompletedProcess(a, 0, rep, "") if "--input" in a else None,
        {"flaresolverr-local@sha256:c3": ("flaresolverr-local:v3.5.2", "beefy/c3.tar")},
        {"flaresolverr-local:v3.5.2": ["ghcr.io/flaresolverr/flaresolverr@sha256:c8"]})
    assert len(calls) == 1 and calls[0][calls[0].index("--input") + 1] == "/local-images/beefy/c3.tar"
    assert "--image-src" not in calls[0]
    assert "flaresolverr-local:v3.5.2 (local build)" in text and "ghcr.io/flaresolverr" not in text


def test_collect_images_falls_back_to_the_base_when_the_tar_scan_fails():
    import json
    import subprocess
    _tmp_dirs()
    rep = json.dumps(_report())
    calls, text = _collect_with(
        lambda a: subprocess.CompletedProcess(a, 0, rep, "") if a[-1].startswith("ghcr.io/") else None,
        {"flaresolverr-local@sha256:c3": ("flaresolverr-local:v3.5.2", "beefy/c3.tar")},
        {"flaresolverr-local:v3.5.2": ["ghcr.io/flaresolverr/flaresolverr@sha256:c8"]})
    assert "--input" in calls[0] and calls[-1][-1] == "ghcr.io/flaresolverr/flaresolverr@sha256:c8"
    assert "ghcr.io/flaresolverr/flaresolverr@sha256:c8 (base of a local image)" in text


def test_code_image_refs_skips_a_variable_base_and_keeps_literal_ones():
    files = {
        "Docker/Movie-Downloads/flaresolverr/Dockerfile": "ARG FLARESOLVERR_BASE=ghcr.io/flaresolverr/flaresolverr:latest\nFROM ${FLARESOLVERR_BASE}\nRUN apt-get update\n",
        "Docker/Other/Dockerfile": "FROM alpine:3.22\n",
    }
    assert code_image_refs(files) == (["alpine:3.22"], 0)
    files["Docker/Movie-Downloads/flaresolverr/Dockerfile"] = "FROM ghcr.io/flaresolverr/flaresolverr@sha256:c8\n"
    assert code_image_refs(files)[0] == ["alpine:3.22", "ghcr.io/flaresolverr/flaresolverr@sha256:c8"]


def test_dt_plan_remote_local_image_with_an_exported_tar_is_planned_from_the_tar():
    from security_scan import dt_plan
    imgs = [{"ref": "flaresolverr-local:v3.5.2", "digest": "flaresolverr-local@sha256:c3", "id": "sha256:c3"},
            {"ref": "clamav-local:latest", "digest": "clamav-local@sha256:cc", "id": "sha256:cc"}]
    plan, _ = dt_plan("beefy", imgs, {"clamav-local": ["alpine:3.22"]}, local={"clamav-local@sha256:cc"},
                      tars={"sha256:c3": "beefy/c3.tar"})
    assert plan == [("beefy/flaresolverr-local", "v3.5.2", "sha256:c3", "/local-images/beefy/c3.tar"),
                    ("beefy/clamav-local", "latest (base alpine:3.22)", "base:alpine:3.22", "alpine:3.22")]


def test_dt_sbom_of_an_exported_tar_reads_it_through_the_read_only_mount():
    from security_scan import _trivy_sbom_cmd, dt_sbom_args
    _tmp_dirs()
    assert dt_sbom_args("beefy", "/local-images/beefy/c3.tar") == ["image", "--input", "/local-images/beefy/c3.tar"]
    assert dt_sbom_args("beefy", "x@sha256:1") == ["image", "--image-src", "remote", "--platform", "linux/amd64", "x@sha256:1"]
    cmd = _trivy_sbom_cmd(dt_sbom_args("beefy", "/local-images/beefy/c3.tar"), local_images=True)
    assert f"{security_scan.STATE / 'local-images'}:/local-images:ro" in cmd and cmd[-1] == "/local-images/beefy/c3.tar"


def test_version_behind_compares_numerically():
    assert security_scan.version_behind("0.75.0", "v0.76.2") == 1
    assert security_scan.version_behind("0.9.0", "0.10.0") == 1
    assert security_scan.version_behind("v8.30.1", "8.30.1") == 0
    assert security_scan.version_behind("1.2.0", "1.1.9") == 0


def test_version_behind_unknown_is_none():
    assert security_scan.version_behind("0.75.0", None) is None
    assert security_scan.version_behind("dev", "1.0.0") is None


def test_trivy_pin_version_reads_the_tag():
    assert security_scan.trivy_pin_version("aquasec/trivy:0.75.0@sha256:abc") == "0.75.0"


def test_trivy_db_updated_parses_nanoseconds():
    meta = '{"UpdatedAt": "2026-11-06T01:07:43.832840315Z", "Version": 2}'
    assert security_scan.trivy_db_updated(meta) == 1793927263


def _freshness(now=1793980800.0, latest="0.76.2"):
    data = {"adguard_filter": 100.0, "trivy_db": 200.0, "trivy_java_db": 300.0}
    versions = {"trivy": ("0.75.0", latest), "clamav": ("1.4.6", None)}
    return security_scan.freshness_samples(data, versions, "2027-08-15", now)


def test_freshness_publishes_data_age_for_each_source():
    got = {s[1]["source"]: s[2] for s in _freshness() if s[0] == "security_data_updated_timestamp_seconds"}
    assert got == {"adguard_filter": 100.0, "trivy_db": 200.0, "trivy_java_db": 300.0}


def test_freshness_flags_a_scanner_behind_upstream():
    assert ("security_scanner_behind", {"tool": "trivy"}, 1) in _freshness()
    assert ("security_scanner_version_info", {"tool": "trivy", "installed": "0.75.0", "latest": "0.76.2"}, 1) in _freshness()


def test_freshness_failed_lookup_is_unknown_not_up_to_date():
    samples = _freshness(latest=None)
    assert ("security_scanner_version_info", {"tool": "trivy", "installed": "0.75.0", "latest": "unknown"}, 1) in samples
    assert not [s for s in samples if s[0] == "security_scanner_behind" and s[1]["tool"] == "trivy"]


def test_freshness_clamav_lts_counts_until_its_end_of_life():
    before = _freshness(now=1793980800.0)
    assert ("security_scanner_behind", {"tool": "clamav"}, 0) in before
    assert ("security_scanner_version_info", {"tool": "clamav", "installed": "1.4.6", "latest": "LTS until 2027-08-15"}, 1) in before
    assert ("security_scanner_behind", {"tool": "clamav"}, 1) in _freshness(now=1830000000.0)


def test_freshness_metrics_have_help_text():
    for name in {s[0] for s in _freshness()}:
        assert name in security_scan.HELPS



# --- acceptance list (trivy-accepted.yaml) ----------------------------------

_NOW = 1794182400.0   # 2026-11-09T00:00:00Z
_ACCEPT = """
vulnerabilities:
  - id: CVE-2026-1
    paths:
      - usr/local/bin/gosu
    statement: "not_affected: package not linked"
    expired_at: 2027-01-15
  - id: CVE-2026-2
    purls:
      - pkg:pypi/setuptools@70.3.0
    statement: "misreport: module not present"
    expired_at: 2026-11-01
  - id: CVE-2026-3
    paths:
      - usr/bin/x
    expired_at: 2027-01-15
  - id: CVE-2026-4
    paths:
      - usr/bin/x
    statement: "too long"
    expired_at: 2027-06-01
  - id: CVE-2026-5
    statement: "no scope, would hide the CVE in every image"
    expired_at: 2027-01-15
  - id: CVE-2026-6
    paths:
      - usr/bin/x
    statement: "no expiry"
  - id: CVE-2026-7
    paths:
      - usr/bin/x
    statement: "real_mitigated: accepted by owner 2026-11-08, internal only, DoS class"
    expired_at: 2027-01-15
  - id: CVE-2026-8
    paths:
      - usr/bin/x
    statement: "real_mitigated: internal only, but no owner decision recorded"
    expired_at: 2027-01-15
  - id: CVE-2026-9
    paths:
      - usr/bin/x
    statement: "probably fine: no known verdict"
    expired_at: 2027-01-15
"""


def test_accept_list_sorts_entries_into_active_expired_and_invalid():
    from security_scan import parse_accept_list
    got = parse_accept_list(_ACCEPT, _NOW)
    assert [e["id"] for e in got["active"]] == ["CVE-2026-1", "CVE-2026-7"]
    assert [e["id"] for e in got["expired"]] == ["CVE-2026-2"]
    # no statement, expiry beyond 90 days, no paths/purls scope, no expiry, real_mitigated without the owner's dated yes, unknown verdict: never applied
    assert sorted(e["id"] for e in got["invalid"]) == ["CVE-2026-3", "CVE-2026-4", "CVE-2026-5", "CVE-2026-6", "CVE-2026-8", "CVE-2026-9"]


def test_accept_list_unparseable_or_empty_applies_nothing():
    from security_scan import parse_accept_list
    bad = parse_accept_list("vulnerabilities: [unclosed", _NOW)
    assert bad["active"] == [] and len(bad["invalid"]) == 1
    assert parse_accept_list("", _NOW) == {"active": [], "expired": [], "invalid": []}


def test_accept_file_for_trivy_holds_only_active_entries():
    import yaml
    from security_scan import write_accept_file, accept_args, vex_dir
    _tmp_dirs()
    assert accept_args() == []
    write_accept_file(_ACCEPT, _NOW)
    doc = yaml.safe_load((vex_dir() / "accepted.trivyignore.yaml").read_text())
    assert [v["id"] for v in doc["vulnerabilities"]] == ["CVE-2026-1", "CVE-2026-7"]
    # a YAML date, not a quoted string: Trivy rejects "2027-01-15" (expects RFC 3339 for strings) and then fails the whole scan
    import datetime
    assert doc["vulnerabilities"][0]["expired_at"] == datetime.date(2027, 1, 15)
    assert accept_args() == ["--ignorefile", "/vex/accepted.trivyignore.yaml", "--show-suppressed"]


def test_accept_file_removed_when_nothing_is_active():
    from security_scan import write_accept_file, accept_args, vex_dir
    _tmp_dirs()
    write_accept_file(_ACCEPT, _NOW)
    write_accept_file("vulnerabilities: []", _NOW)
    assert not (vex_dir() / "accepted.trivyignore.yaml").exists() and accept_args() == []


def test_accept_samples_count_states_and_publish_each_expiry():
    from security_scan import parse_accept_list, accept_samples
    s = accept_samples(parse_accept_list(_ACCEPT, _NOW))
    assert ("security_accept_entries", {"state": "active"}, 2) in s
    assert ("security_accept_entries", {"state": "expired"}, 1) in s
    assert ("security_accept_entries", {"state": "invalid"}, 6) in s
    exp = [x for x in s if x[0] == "security_accept_expiry_timestamp_seconds"]
    # expired entries keep their series so the alert can name them; invalid ones have no usable expiry
    assert exp == [("security_accept_expiry_timestamp_seconds", {"id": "CVE-2026-1", "scope": "usr/local/bin/gosu"}, 1799971200.0),
                   ("security_accept_expiry_timestamp_seconds", {"id": "CVE-2026-7", "scope": "usr/bin/x"}, 1799971200.0),
                   ("security_accept_expiry_timestamp_seconds", {"id": "CVE-2026-2", "scope": "pkg:pypi/setuptools@70.3.0"}, 1793491200.0)]
    for name in {x[0] for x in s}:
        assert name in security_scan.HELPS


def test_count_accepted_counts_only_ignored_fixable_findings():
    from security_scan import count_accepted, count_fixable
    rep = {"Results": [{
        "Vulnerabilities": [{"Severity": "HIGH", "FixedVersion": "2"}],
        "ExperimentalModifiedFindings": [
            {"Type": "vulnerability", "Status": "ignored", "Finding": {"Severity": "CRITICAL", "FixedVersion": "1.1"}},
            {"Type": "vulnerability", "Status": "ignored", "Finding": {"Severity": "HIGH", "FixedVersion": "1.1"}},
            {"Type": "vulnerability", "Status": "ignored", "Finding": {"Severity": "HIGH"}},
            # a Dependency-Track decision passed as VEX is not an acceptance from the list
            {"Type": "vulnerability", "Status": "not_affected", "Finding": {"Severity": "HIGH", "FixedVersion": "1"}},
        ]}]}
    assert count_accepted(rep) == {"CRITICAL": 1, "HIGH": 1, "MEDIUM": 0, "LOW": 0, "UNKNOWN": 0}
    # accepted findings are not in Vulnerabilities, so they never count as open
    assert count_fixable(rep)["HIGH"] == 1
    assert count_accepted({})["CRITICAL"] == 0


def test_trivy_flags_add_the_accept_list_to_every_scan():
    from security_scan import triage_args, write_accept_file, match_script
    _tmp_dirs()
    assert triage_args("fastpi", "caddy:2") == []
    write_accept_file(_ACCEPT, _NOW)
    assert triage_args("fastpi", "caddy:2") == ["--ignorefile", "/vex/accepted.trivyignore.yaml", "--show-suppressed"]
    assert match_script({"n1": "caddy:2"}, "fastpi").count("--ignorefile /vex/accepted.trivyignore.yaml") == 1


def test_repo_accept_list_is_valid_and_fully_applied():
    from security_scan import parse_accept_list, ACCEPT_FILE
    import time
    got = parse_accept_list(ACCEPT_FILE.read_text(), time.time())
    assert got["invalid"] == [], [e.get("id") for e in got["invalid"]]
    for e in got["active"]:
        assert e["statement"].split(":")[0] in ("misreport", "not_affected", "real_mitigated"), e["id"]

# --- HELP/TYPE shared across per-host files -------------------------------------

def test_publish_rewrites_help_of_stale_sibling_host_file():
    from security_scan import publish, HELPS
    d = _tmp_dirs()
    old = ('# HELP security_image_updates old help\n# TYPE security_image_updates gauge\n'
           'security_image_updates{host="tower",type="minor"} 3\n')
    tower = d / "textfile" / "security_cup_tower.prom"
    tower.write_text(old)
    publish("cup-fastpi", [("security_image_updates", {"host": "fastpi", "type": "minor"}, 1)], HELPS)
    new_help = f"# HELP security_image_updates {HELPS['security_image_updates']}"
    assert tower.read_text().splitlines()[0] == new_help
    assert 'security_image_updates{host="tower",type="minor"} 3' in tower.read_text()
    assert (d / "textfile" / "security_cup_fastpi.prom").read_text().splitlines()[0] == new_help
    assert oct(tower.stat().st_mode & 0o777) == "0o644"


def test_republished_clamav_file_syncs_help_to_sibling():
    d = _tmp_dirs()
    sib = d / "textfile" / "clamav_tower.prom"
    sib.write_text("# HELP clamav_last_scan_timestamp_seconds stale\n# TYPE clamav_last_scan_timestamp_seconds gauge\n"
                   "clamav_last_scan_timestamp_seconds 5\n")
    prom = ("# HELP clamav_last_scan_timestamp_seconds fresh\n# TYPE clamav_last_scan_timestamp_seconds gauge\n"
            "clamav_last_scan_timestamp_seconds 9\n")
    collect_av("beefy", lambda what: {"prom": prom, "hook": None, "infected": ""}[what])
    assert sib.read_text().splitlines()[0].endswith(" fresh")
    assert sib.read_text().splitlines()[-1].endswith(" 5")



# --- local builds: base image and upstream release updates --------------------

def test_version_tag_keeps_prefix_and_suffix():
    from security_scan import version_tag
    assert version_tag("v1.9.6") == ("v", (1, 9, 6), "")
    assert version_tag("1.30.6-alpine3.24") == ("", (1, 30, 6), "-alpine3.24")
    assert version_tag("3.11-slim-bookworm") is None
    assert version_tag("latest") is None


def test_newer_release_same_prefix_and_suffix_only():
    from security_scan import newer_release
    tags = ["v1.9.5", "v1.9.6", "v1.9.7", "v1.10.0", "v1.10.0-cuda", "latest", "1.11.0"]
    assert newer_release("v1.9.6", tags) == "v1.10.0"
    assert newer_release("v1.10.0", tags) == ""
    assert newer_release("1.30.6-alpine3.24", ["1.31.7-alpine3.24", "1.31.8-alpine3.23", "1.32.0"]) == "1.31.7-alpine3.24"
    assert newer_release("3.11-slim-bookworm", ["3.12-slim-bookworm"]) == ""


def test_split_base_ref():
    from security_scan import split_base
    assert split_base("python:3.11-slim-bookworm@sha256:aa") == ("python", "3.11-slim-bookworm", "sha256:aa")
    assert split_base("ghcr.io/linuxserver/mods@sha256:bb") == ("ghcr.io/linuxserver/mods", "", "sha256:bb")
    assert split_base("localhost:5000/x") == ("localhost:5000/x", "latest", "")


def test_local_base_updates_reports_moved_pin_and_new_release():
    from security_scan import local_base_updates
    bases = {"libretranslate-local:v1.9.6": ["libretranslate/libretranslate:v1.9.6@sha256:11", "python:3.11-slim-bookworm@sha256:22"],
             "clamav-local:latest": ["alpine:3.24.3@sha256:33"]}
    digests = {"libretranslate/libretranslate:v1.9.6": "sha256:11", "python:3.11-slim-bookworm": "sha256:99", "alpine:3.24.3": "sha256:33"}
    tags = {"libretranslate/libretranslate": ["v1.9.6", "v1.9.7"], "alpine": ["3.24.3"]}
    asked = []
    found, errors = local_base_updates(bases, lambda r: asked.append(r) or digests[r], lambda n: tags[n])
    assert errors == []
    assert found == [("libretranslate-local:v1.9.6", "libretranslate/libretranslate:v1.9.6", "upstream", "v1.9.7"),
                     ("libretranslate-local:v1.9.6", "python:3.11-slim-bookworm", "base", "")]
    assert len(asked) == len(set(asked))


def test_local_base_updates_unpinned_base_is_only_checked_for_releases():
    from security_scan import local_base_updates
    found, errors = local_base_updates({"jf-local:1": ["lscr.io/linuxserver/jellyfin:12.4ubu2604-ls57"]},
                                       lambda r: 1 / 0, lambda n: ["12.5ubu2604-ls58"])
    assert (found, errors) == ([], [])


def test_local_base_updates_collects_lookup_errors():
    from security_scan import local_base_updates

    def boom(_):
        raise OSError("429 too many requests")
    found, errors = local_base_updates({"a-local:1": ["alpine:3.24.3@sha256:33"]}, boom, boom)
    assert found == [] and len(errors) == 2 and "alpine:3.24.3" in errors[0]


def test_local_base_samples_count_both_kinds_and_name_the_base():
    from security_scan import local_base_samples
    found = [("libretranslate-local:v1.9.6", "libretranslate/libretranslate:v1.9.6", "upstream", "v1.9.7"),
             ("libretranslate-local:v1.9.6", "python:3.11-slim-bookworm", "base", "")]
    s = local_base_samples("beefy", found)
    assert ("security_image_updates", {"host": "beefy", "type": "base"}, 1) in s
    assert ("security_image_updates", {"host": "beefy", "type": "upstream"}, 1) in s
    assert ("security_image_update_info", {"host": "beefy", "type": "upstream",
            "reference": "libretranslate-local:v1.9.6 (base libretranslate/libretranslate:v1.9.6, v1.9.7 out)"}, 1) in s
    assert ("security_image_update_info", {"host": "beefy", "type": "base",
            "reference": "libretranslate-local:v1.9.6 (base python:3.11-slim-bookworm, new digest)"}, 1) in s
    assert local_base_samples("beefy", []) == [("security_image_updates", {"host": "beefy", "type": "base"}, 0),
                                               ("security_image_updates", {"host": "beefy", "type": "upstream"}, 0)]


def test_built_bases_keeps_only_compose_built_images():
    from security_scan import built_bases
    bases = {"libretranslate-local:v1.9.6": ["python:3.11-slim-bookworm@sha256:22"],
             "lingarr/lingarr:1.4.1": ["python:3.11-slim-bookworm@sha256:22"]}
    assert built_bases(bases, {"libretranslate-local:v1.9.6"}) == {"libretranslate-local:v1.9.6": ["python:3.11-slim-bookworm@sha256:22"]}


def test_cached_local_bases_reads_when_awake_and_falls_back_to_the_cache():
    from security_scan import cached_local_bases
    _tmp_dirs()
    got = cached_local_bases("beefy", lambda: {"a-local:1": ["alpine:3"]}, awake=True)
    assert got == {"a-local:1": ["alpine:3"]}
    assert cached_local_bases("beefy", lambda: 1 / 0, awake=False) == got
    try:
        cached_local_bases("tower", lambda: 1 / 0, awake=False)
        raise AssertionError("expected NoData")
    except NoData:
        pass


def test_registry_auth_header_parse():
    from security_scan import parse_www_authenticate
    h = 'Bearer realm="https://auth.docker.io/token",service="registry.docker.io",scope="repository:library/python:pull"'
    assert parse_www_authenticate(h) == {"realm": "https://auth.docker.io/token", "service": "registry.docker.io",
                                         "scope": "repository:library/python:pull"}


def test_registry_location():
    from security_scan import registry_location
    assert registry_location("python") == ("registry-1.docker.io", "library/python")
    assert registry_location("libretranslate/libretranslate") == ("registry-1.docker.io", "libretranslate/libretranslate")
    assert registry_location("docker.io/library/alpine") == ("registry-1.docker.io", "library/alpine")
    assert registry_location("lscr.io/linuxserver/jellyfin") == ("lscr.io", "linuxserver/jellyfin")
    assert registry_location("ghcr.io/a/b") == ("ghcr.io", "a/b")



def _run_cli(script, args, env_paths):
    """Runs the script with stub docker/ssh/git/sudo on PATH that only record a call. -> (rc, output, calls, created paths)."""
    import os
    import subprocess
    import tempfile
    with tempfile.TemporaryDirectory() as t:
        tmp = Path(t)
        (tmp / "bin").mkdir()
        for tool in ("docker", "ssh", "git", "sudo", "curl", "trivy", "gitleaks"):
            stub = tmp / "bin" / tool
            stub.write_text(f"#!/bin/sh\necho {tool} \"$@\" >> {tmp}/calls\nexit 1\n")
            stub.chmod(0o755)
        env = dict(os.environ, PATH=f"{tmp}/bin:/usr/bin:/bin", **{k: str(tmp / k) for k in env_paths})
        r = subprocess.run([sys.executable, str(script), *args], capture_output=True, text=True, env=env, timeout=60)
        calls = (tmp / "calls").read_text() if (tmp / "calls").exists() else ""
        made = [k for k in env_paths if (tmp / k).exists()]
        return r.returncode, r.stdout + r.stderr, calls, made


def test_wg_chores_is_in_the_secret_and_code_scans():
    assert security_scan.REPOS["wg-chores"] == "https://github.com/tomigorn/WG-Chores.git"
    assert security_scan.CODE_REPOS["wg-chores"] == "linux/arm64"
    assert "wg-chores" in security_scan.LIB_REPOS and "fastpi" not in security_scan.LIB_REPOS


def test_lib_findings_keeps_fixable_critical_high_per_lockfile_and_lists_clean_targets_as_scanned():
    report = {"Results": [
        {"Target": "Cargo.lock", "Vulnerabilities": [
            {"VulnerabilityID": "CVE-1", "PkgName": "rustls", "Severity": "HIGH", "FixedVersion": "0.23.5"},
            {"VulnerabilityID": "CVE-2", "PkgName": "x", "Severity": "HIGH"},
            {"VulnerabilityID": "CVE-3", "PkgName": "y", "Severity": "MEDIUM", "FixedVersion": "2"}]},
        {"Target": "web/package-lock.json"},
    ]}
    cur, scanned = security_scan.lib_findings("wg-chores", report)
    assert cur == {"wg-chores:Cargo.lock|CVE-1|rustls": "HIGH"}
    assert scanned == {"wg-chores:Cargo.lock", "wg-chores:web/package-lock.json"}


def test_lib_findings_without_lockfiles_is_empty_not_an_error():
    for rep in ({}, {"Results": None}, {"Results": []}):
        assert security_scan.lib_findings("wg-chores", rep) == ({}, set())


def test_help_and_unknown_groups_print_usage_and_do_nothing():
    script = Path(__file__).parent / "security_scan.py"
    for args, want in ((["--help"], 0), (["-h"], 0), (["--bogus"], 2), (["secrets", "nonsense"], 2)):
        rc, out, calls, made = _run_cli(script, args, ["SECSCAN_STATE", "SECSCAN_TEXTFILE"])
        assert rc == want, (args, rc, out)
        assert "Usage: security_scan.py" in out, args
        assert calls == "" and made == [], (args, calls, made)


def test_repo_leak_samples_carry_the_repos_web_url():
    out = repo_leak_samples("wg-chores", "https://github.com/tomigorn/WG-Chores.git", {"generic-api-key": 1})
    url = "https://github.com/tomigorn/WG-Chores"
    assert out == [
        ("security_repo_leaks_total", {"repo": "wg-chores", "url": url}, 1),
        ("security_repo_leaks", {"repo": "wg-chores", "rule": "generic-api-key"}, 1),
    ]


def test_repo_leak_samples_clean_repo_reports_zero():
    out = repo_leak_samples("fastpi", "https://github.com/tomigorn/HomeLab-FastPi.git", {})
    assert out == [("security_repo_leaks_total", {"repo": "fastpi", "url": "https://github.com/tomigorn/HomeLab-FastPi"}, 0)]



def test_feed_image_record_keeps_versions_and_marks_suppressed_findings():
    from security_scan import feed_image_record
    rep = {"Metadata": {"ImageConfig": {"config": {"Labels": {"org.opencontainers.image.version": "13.3.0"}}}},
           "Results": [{"Target": "t", "Vulnerabilities": [
               {"VulnerabilityID": "CVE-1", "PkgName": "openssl", "InstalledVersion": "3.0.1", "FixedVersion": "3.0.2", "Severity": "HIGH"}],
               "ExperimentalModifiedFindings": [
               {"Type": "vulnerability", "Status": "not_affected", "Finding": {"VulnerabilityID": "CVE-2", "PkgName": "zlib", "InstalledVersion": "1.2", "Severity": "CRITICAL"}},
               {"Type": "secret", "Status": "ignored", "Finding": {"RuleID": "x"}}]}]}
    rec = feed_image_record("grafana/grafana:13.3.0", rep)
    assert rec == {"image": "grafana/grafana:13.3.0", "version": "13.3.0", "findings": [
        {"id": "CVE-1", "pkg": "openssl", "installed": "3.0.1", "fixed": "3.0.2", "severity": "HIGH", "suppressed": False},
        {"id": "CVE-2", "pkg": "zlib", "installed": "1.2", "fixed": "", "severity": "CRITICAL", "suppressed": True}]}


def test_feed_image_record_without_label_has_empty_version():
    from security_scan import feed_image_record
    assert feed_image_record("x:latest", {"Results": []}) == {"image": "x:latest", "version": "", "findings": []}


def test_collect_images_writes_the_feed_snapshot_per_host():
    import json
    import subprocess
    _tmp_dirs()
    rep = {"Results": [{"Target": "t", "Vulnerabilities": [
        {"VulnerabilityID": "CVE-1", "PkgName": "chromium", "InstalledVersion": "150", "FixedVersion": "156", "Severity": "CRITICAL"}]}]}
    _collect_with(lambda a: subprocess.CompletedProcess(a, 0, json.dumps(rep), "") if "--input" in a else None,
                  {"flaresolverr-local@sha256:c3": ("flaresolverr-local:v3.5.2", "beefy/c3.tar")}, {})
    snap = json.loads((security_scan.STATE / "feed" / "images-beefy.json").read_text())
    assert snap["host"] == "beefy" and snap["scanned_at"] > 0
    assert snap["images"] == [{"image": "flaresolverr-local:v3.5.2", "version": "", "findings": [
        {"id": "CVE-1", "pkg": "chromium", "installed": "150", "fixed": "156", "severity": "CRITICAL", "suppressed": False}]}]


def test_export_dt_vex_writes_the_feed_snapshot_of_all_findings():
    import json
    from security_scan import export_dt_vex, vex_dir
    _tmp_dirs()
    vex_dir().mkdir()
    open_f = _finding("pkg:golang/github.com/grafana/grafana@v13.3.0", "CVE-1", None, aliases=[{"ghsaId": "GHSA-a"}])
    open_f["component"].update(name="github.com/grafana/grafana", version="v13.3.0")
    open_f["vulnerability"]["patchedVersions"] = "13.3.1"
    projects = [{"name": "fastpi/grafana/grafana", "version": "13.3.0", "uuid": "ua"}, {"name": "beefy/x", "version": "1", "uuid": "ub"},
                {"name": "fastpi", "uuid": "parent"}]
    export_dt_vex(FakeVexDt({"ua": [open_f, _finding("pkg:deb/b@1", "CVE-2", "NOT_AFFECTED")]}, broken={"ub"}), projects)
    snap = json.loads((security_scan.STATE / "feed" / "dt.json").read_text())
    assert snap["fetched_at"] > 0 and snap["failed"] == ["beefy/x"]
    assert snap["projects"] == [{"name": "fastpi/grafana/grafana", "version": "13.3.0", "findings": [
        {"id": "CVE-1", "aliases": ["GHSA-a"], "component": "github.com/grafana/grafana", "version": "v13.3.0", "fixed": "13.3.1", "suppressed": False},
        {"id": "CVE-2", "aliases": [], "component": "x", "version": "1", "fixed": "", "suppressed": True}]}]


def test_cup_url_default_is_the_published_loopback_port():
    # Cup publishes 8000 only on 127.0.0.1 since 2026-12-23 (Docker/Cup/docker-compose.yaml); the old gateway 172.24.0.1 is refused
    import re
    compose = (Path(__file__).parents[2] / "Docker/Cup/docker-compose.yaml").read_text()
    published = re.search(r'- "([0-9.]+):8000:8000"', compose).group(1)
    assert security_scan.CUP_URL == f"http://{published}:8000", security_scan.CUP_URL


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
