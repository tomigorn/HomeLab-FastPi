# fastpi: automatic reboot when required

Status: 🔨 built 2026-12-17, first real run 2026-12-18 04:30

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
- `fastpi-boot-check.service` (every boot, acts only after an auto reboot): waits up to 10 min for containers to settle, then the edge post-update checks (Traefik, Authentik, CrowdSec, adguard, cloudflared), the SSO canary login (`canary-verify.sh`), LAN DNS, the public path (`home.holy-grail.ch` via Cloudflare DNS); Telegram summary.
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

## Decisions
- 2026-12-17, owner ("implement, then do all as needed"; "the reboot can happen tonight"): automatic reboot only when required, fixed window Sunday 04:30, plus a one-off 2026-12-18 04:30 for kernel 6.18.65 + dbus. No fixed weekly reboot.
- 2026-12-17, coordinator: idle Claude sessions stay alive for days, so not "any claude process": skip when a batch runs or any session was active in the last 30 min. An idle session older than that is ended by the reboot (its transcript survives).
- One-off: a transient timer (`systemd-run --on-calendar`), nothing to remove from the repo afterwards; it is gone after the reboot.
- Boot check acts only after an auto reboot (state file), not on every boot: a canary login and Telegram on every boot is noise; other boots are covered by `HostRebooted`.
- 2026-12-17, verifier finding: preconditions fail closed (a check that cannot be evaluated skips: `cannot check <x>`); batch detection case-insensitive on any line with "batch" and "running"; no reboot when the state file cannot be written; boot check only on a new boot id within 30 min of the marker.
- Bash, not Rust: the sibling system scripts in `Server/` are bash with bash tests; the logic is a list of checks.

## Untouched
- No restart of Traefik, Authentik, CrowdSec or AdGuard; the reboot restarts them through Docker's restart policies.
- beefy's and tower's reboot rules.
