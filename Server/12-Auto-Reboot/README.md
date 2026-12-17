# 12 - Automatic reboot

fastpi reboots by itself only when a reboot is required (`/var/run/reboot-required`, e.g. a new kernel), Sunday 04:30, and only when nothing runs. Nobody reboots fastpi by hand. Spec: `docs/specs/fastpi-auto-reboot.md`.

| Part | What |
|---|---|
| Window | `fastpi-auto-reboot.timer`: Sun 04:30 Europe/Zurich, `Persistent=false` (a missed window waits a week) |
| Decision | `fastpi-auto-reboot.service` (root) runs the root copy `/usr/local/libexec/fastpi/fastpi-auto-reboot.sh`; skipped = log line `auto-reboot: skip: <reasons>`, exit 0 |
| Before the reboot | Telegram `notify.sh action` (direct API, not through Traefik) "rebooting for <packages>", state `/var/lib/fastpi-auto-reboot/last-reboot`, then `systemctl reboot` |
| After the reboot | `fastpi-boot-check.service` (pi, every boot, acts only after an auto reboot): waits 2-10 min for containers to settle, then post-update checks Traefik, Authentik, CrowdSec, adguard, cloudflared, SSO canary login (`canary-verify.sh`), LAN DNS (`sso.holy-grail.ch` @192.168.1.2), public path (`home.holy-grail.ch` via Cloudflare DNS → 200); Telegram OK or the failed checks |
| Metrics | `fastpi_auto_reboot.prom`: `fastpi_auto_reboot_last_result{result,reason}`, `_last_run_timestamp_seconds`, `_pending_since_timestamp_seconds`; `fastpi_boot_check.prom`: `fastpi_boot_check_ok`, `_failed_checks`, `_timestamp_seconds` |
| Alert | `AutoRebootPendingLong` (warning): a required reboot waits > 21 days (`Docker/grafana/prometheus/rules/auto-reboot.yml`) |

## Preconditions (all must hold, else skip)
| Check | Skip reason |
|---|---|
| `/var/run/reboot-required` exists | `no reboot required` |
| no `**Batch … running` line in `~/notes/docs/claude/now.md` | `batch running` |
| no Claude transcript (`~/.claude/projects/**/*.jsonl`) written in the last 30 min | `claude session active in the last 30 min` |
| none active: `fastpi-backup`, `fastpi-restore-test`, `beefy-repo-maint`, `auto-update`, `version-bump`, `image-cleanup`, `apt-daily`, `apt-daily-upgrade` | `<unit> active` |
| no `restic` process, no lock younger than 30 min in beefy's repo (`beefy-backup` writes from 04:26) | `restic running`, `beefy backup writing` |
| no apt/dpkg lock held (`fuser`) | `apt/dpkg lock held` |
| no `docker build` / `buildx build` / `compose build` | `docker build running` |
| uptime > 1 h, last auto reboot > 24 h ago | `uptime …`, `last auto reboot … h ago` |
| root filesystem < 95 % and not read-only | `root filesystem … % full`, `root filesystem read-only` |

An idle Claude session (no transcript write for 30 min) is ended by the reboot; its transcript survives (`claude --resume`). claude-here and Remote Control sessions come back with their units.

| Task | Command (fastpi, `~/Projects`) |
|---|---|
| Install / update | `bash Server/12-Auto-Reboot/install.sh` |
| One-off window (transient timer, gone after the next boot) | `bash Server/12-Auto-Reboot/install.sh --once '2026-12-18 04:30'` |
| What would it do now | `sudo bash /usr/local/libexec/fastpi/fastpi-auto-reboot.sh --dry-run` |
| Tests | `bash Server/12-Auto-Reboot/test_fastpi_auto_reboot.sh` |
| Log | `journalctl -u fastpi-auto-reboot -u fastpi-boot-check` |
| Timers | `systemctl list-timers 'fastpi-auto-reboot*'` |
