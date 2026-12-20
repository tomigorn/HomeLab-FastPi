# 12 - Automatic reboot

fastpi reboots by itself only when a reboot is required (`/var/run/reboot-required`, e.g. a new kernel), Sunday 04:30, and only when nothing runs. Nobody reboots fastpi by hand. After every boot (reboot or power loss) it starts the containers Docker did not bring back. Spec: `docs/specs/fastpi-auto-reboot.md`.

| Part | What |
|---|---|
| Window | `fastpi-auto-reboot.timer`: Sun 04:30 Europe/Zurich, `Persistent=false` (a missed window waits a week) |
| Decision | `fastpi-auto-reboot.service` (root) runs the root copy `/usr/local/libexec/fastpi/fastpi-auto-reboot.sh`; skipped = log line `auto-reboot: skip: <reasons>`, exit 0 |
| Before the reboot | Telegram `notify.sh action` (direct API, not through Traefik) "rebooting for <packages>", state `/var/lib/fastpi-auto-reboot/last-reboot` (`<epoch> <boot id>`), then `systemctl reboot` |
| Container snapshot | `fastpi-container-snapshot.service` (pi, at shutdown) and `fastpi-container-snapshot-refresh.timer` (every 5 min, first 15 min after boot: covers a power loss) write the running `always`/`unless-stopped` containers to `~/.local/state/fastpi-boot-check/running-containers` |
| Every boot | `fastpi-boot-check.service` (pi): 10 min after boot starts each snapshot container that is not running (Docker skips `unless-stopped` containers flagged by `docker kill -s`), 30 s later Telegram (`notify.sh action`, direct) naming the started and the still-down ones; nothing when all came back; no snapshot: Telegram |
| After an automatic reboot | `fastpi-boot-check.service` also, on a boot with another boot id that started within 30 min of `last-reboot`, once per reboot): waits 2-10 min for containers to settle, then post-update checks Traefik, Authentik, CrowdSec, adguard, cloudflared, SSO canary login (`canary-verify.sh`), LAN DNS (`sso.holy-grail.ch` @192.168.1.2), public paths (`wiki.holy-grail.ch` through the Cloudflare tunnel → 302 to the SSO, `sso.holy-grail.ch` login page direct → 200); Telegram OK or the failed checks |
| Metrics | `fastpi_auto_reboot.prom`: `fastpi_auto_reboot_last_result{result,reason}`, `_last_run_timestamp_seconds`, `_pending_since_timestamp_seconds`; `fastpi_boot_check.prom`: `fastpi_boot_check_ok`, `_failed_checks`, `_timestamp_seconds` |
| Alert | `AutoRebootPendingLong` (warning): a required reboot waits > 21 days (`Docker/grafana/prometheus/rules/auto-reboot.yml`) |

## Preconditions (all must hold, else skip)
Fail closed: a check that cannot be evaluated (file missing or unreadable, command error, not a number) skips with `cannot check <x>`. A batch counts as running when a bold `now.md` status line (starting `**`) mentions a batch and "running" (any case), except "No batch running"; headers and other lines do not count. If the state file cannot be written, no reboot, Telegram "state write failed".

| Check | Skip reason |
|---|---|
| `/var/run/reboot-required` exists | `no reboot required` |
| no bold status line with "batch" and "running" in `~/notes/docs/claude/now.md` | `batch running` |
| no Claude transcript (`~/.claude/projects/**/*.jsonl`) written in the last 30 min | `claude session active in the last 30 min` |
| none active: `fastpi-backup`, `fastpi-restore-test`, `beefy-repo-maint`, `auto-update`, `version-bump`, `image-cleanup`, `apt-daily`, `apt-daily-upgrade`, `vl-feeder-pass` (CVE import, owner 2026-12-17) | `<unit> active` |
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
| What would it do now (as root: the apt/dpkg lock is not visible to pi) | `sudo bash /usr/local/libexec/fastpi/fastpi-auto-reboot.sh --dry-run` (root copy is 0644 like every `install-root-scripts.sh` copy, so always through `bash`) |
| Tests | `bash Server/12-Auto-Reboot/test_fastpi_auto_reboot.sh` |
| Log | `journalctl -u fastpi-auto-reboot -u fastpi-boot-check -u fastpi-container-snapshot -u fastpi-container-snapshot-refresh` |
| Timers | `systemctl list-timers 'fastpi-auto-reboot*' 'fastpi-container-snapshot*'` |
