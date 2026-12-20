# fastpi: automatic reboot when required

Status: 🔨 built 2026-12-17; fix 2 (containers after boot, now.md) ✅ 2026-12-19 items 1–6 (verifier pass); item 7 waits for the next real reboot

fastpi reboots by itself, but only when a reboot is required (`/var/run/reboot-required`), Sunday 04:30, and only when nothing is going on. After such a reboot a boot check verifies the edge and sends a Telegram summary. Code and docs: `Server/12-Auto-Reboot/`.

## What it does
- `fastpi-auto-reboot.timer`: Sun 04:30 Europe/Zurich, `Persistent=false` (a missed window is not caught up).
- `fastpi-auto-reboot.service` (root) runs `fastpi-auto-reboot.sh`: reboots only if all hold, else logs the reasons and exits 0:
  - `/var/run/reboot-required` exists
  - no Claude batch running (no `now.md` line with "batch" and "running", any case; "No batch running" excepted)
  - fail closed: any check that cannot be evaluated skips (`cannot check <x>`)
  - no Claude session active in the last 30 min (newest transcript `~/.claude/projects/**/*.jsonl`)
  - no backup, restore, update or apt job active (`fastpi-backup`, `fastpi-restore-test`, `beefy-repo-maint`, `auto-update`, `version-bump`, `image-cleanup`, `apt-daily`, `apt-daily-upgrade`), no `restic` process, no fresh lock in beefy's repo on fastpi (`beefy-backup` writes 04:26)
  - no apt/dpkg lock held, no docker image build running
  - uptime > 1 h, last auto reboot > 24 h ago
  - root filesystem below 95 % and not read-only
- Before rebooting: Telegram (`notify.sh action`, direct API, not through Traefik) "rebooting for <packages>", state file, then `systemctl reboot`.
- `fastpi-boot-check.service` (every boot, acts only after an auto reboot): waits up to 10 min for containers to settle, then the edge post-update checks (Traefik, Authentik, CrowdSec, adguard, cloudflared), the SSO canary login (`canary-verify.sh`), LAN DNS, the public paths (`wiki` through the Cloudflare tunnel, `sso` login direct; `home` retired 2026-12-20); Telegram summary.
- Metrics (node-exporter textfile): last run, result, skip reason, pending since; boot check result. Alert `AutoRebootPendingLong` when a required reboot waits > 21 days.

## Done-list
1. Decision logic tested: each precondition skips with its reason, all ok calls the reboot command once, one per 24 h, uptime guard, Claude activity rule (`test_fastpi_auto_reboot.sh`).
2. Units pass `systemd-analyze verify`; `systemctl list-timers` shows 2026-12-18 04:30 (one-off) and Sun 04:30.
3. Dry run on fastpi now: skip, Claude session active.
4. Boot check tested with stubs (only after an auto reboot, summary OK / failed names).
5. Alert rule with promtool test.
6. Rules: machine.md and batch `fastpi.md`: Claude never reboots fastpi by hand; the only reboot is `fastpi-auto-reboot`.
7. Docs: `Server/12-Auto-Reboot/README.md`, night schedule, post-update check `Host`.
8. First real run 2026-12-18 04:30: rebooted (or skipped with a reason), boot check Telegram OK.

## Fix 2 (2026-12-19): containers after boot, now.md

### Goal
After any reboot or power loss every container that ran before comes back, and Telegram says so when Docker did not do it itself. Auto-reboot detects a running batch only from now.md's status line.

### Root causes (2026-12-19, logs and a throwaway-container test)
- `docker kill -s HUP <c>` (config reload) sets Docker's `HasBeenManuallyStopped` on a running container (Docker 29.10.2); only start/restart clears it. At boot dockerd skips `unless-stopped` containers with the flag: crowdsec, prometheus, blackbox-exporter, blackbox-exporter-wan on 2026-12-17 (started by hand 6 min later). On 2026-12-19 traefik, crowdsec, prometheus carry it.
- `container-exporter` reads the same flag as "stopped on purpose" (`expected_down=0`); Prometheus was itself down < 10 min, its Telegram fallback waits 10 min.
- now.md header "What the running batch is doing" matches the batch check: every window would skip. The 2026-12-18 one-off did not run because of a manual reboot 2026-12-17 22:24 (timer and reboot-required gone), not a bug.

### Done-list
1. Reload without the flag: test that `docker exec <c> kill -HUP 1` leaves `HasBeenManuallyStopped` false (throwaway container, real command); `crowdsec-autoupdate.sh` uses it; no `docker kill -s HUP` left in repo scripts and docs (grep); rule line in `~/Projects/CLAUDE.md`.
2. `container-exporter`: metric for "running but flagged", alert `ContainerRestartBlocked` (promtool test); live: fires for traefik, crowdsec, prometheus before item 4 (Prometheus API).
3. Shutdown snapshot + boot check on every boot: list of running containers written at shutdown; 10 min after boot the check starts each listed container that is not running and sends Telegram directly (not via Prometheus) naming the started and the still-down ones; nothing when all came back. Edge checks and canary login stay auto-reboot only. Tests with stubs; real run of the check script against a stub snapshot with a flagged, stopped throwaway container: started, Telegram received.
4. Flag cleared: `docker restart traefik crowdsec prometheus` after item 2 is live; `docker logs traefik` without errors, post-update checks for Traefik and CrowdSec pass, the alert resolves.
5. now.md: batch detection reads only the bold status line (`**…batch…running…**`, not "No batch running"); test with the real header line; dry run with a stub reboot-required on fastpi shows no "batch running".
6. Docs: `Server/12-Auto-Reboot/README.md`, `CUSTOMIZATIONS.md` if a service changes, roadmap, this spec; Notes/Tech stack/Machines per Done-check.
7. At the next real reboot (window or by hand, owner's call): boot-check Telegram arrives, no container missing.

### Build notes (2026-12-19)
- Only `unless-stopped` is affected: `always` restarts at daemon start even after a manual stop (Docker docs), so `container_restart_blocked` covers running `unless-stopped` containers.
- The snapshot is also refreshed every 5 min (first 15 min after boot, after the boot check read it): a shutdown-only snapshot is stale after a power loss and would start containers stopped on purpose since.
- Telegram HTML: a literal `<name>` made the API answer 400 on the first real run; test guards the tags.

### Untouched
- `live-restore`, restart policies, compose files of the services.
- The auto-reboot preconditions other than the batch check; the timer stays as is (not paused, 2026-12-19).
- No reboot of fastpi; restarts only as in item 4.

## Decisions
- 2026-12-17, owner ("implement, then do all as needed"; "the reboot can happen tonight"): automatic reboot only when required, fixed window Sunday 04:30, plus a one-off 2026-12-18 04:30 for kernel 6.18.65 + dbus. No fixed weekly reboot.
- 2026-12-17, coordinator: idle Claude sessions stay alive for days, so not "any claude process": skip when a batch runs or any session was active in the last 30 min. An idle session older than that is ended by the reboot (its transcript survives).
- One-off: a transient timer (`systemd-run --on-calendar`), nothing to remove from the repo afterwards; it is gone after the reboot.
- Boot check acts only after an auto reboot (state file), not on every boot: a canary login and Telegram on every boot is noise; other boots are covered by `HostRebooted`.
- 2026-12-17, verifier finding: preconditions fail closed (a check that cannot be evaluated skips: `cannot check <x>`); batch detection case-insensitive on any line with "batch" and "running"; no reboot when the state file cannot be written; boot check only on a new boot id within 30 min of the marker.
- Bash, not Rust: the sibling system scripts in `Server/` are bash with bash tests; the logic is a list of checks.

- 2026-12-19, owner ("all as recommended"): reload via `docker exec <c> kill -HUP 1`; both alerts (flag-while-running and boot check on every boot); the boot check starts missing containers from the shutdown snapshot itself, Traefik and CrowdSec included (standing yes for this boot-time start only), then alerts; clear the flag on traefik/crowdsec/prometheus with `docker restart` in the build session after the new alert is live; batch detection from the bold status line only; timer not paused for 2026-12-20 (no reboot required, apt-daily-upgrade at 05:15 is after the window).

## Untouched
- No restart of Traefik, Authentik, CrowdSec or AdGuard; the reboot restarts them through Docker's restart policies.
- beefy's and tower's reboot rules.
