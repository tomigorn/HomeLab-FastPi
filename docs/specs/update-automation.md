# Update automation (fastpi, beefy, tower)

Every update that can be automated runs with a check and a rollback; the owner is told in the 19:00 digest. Details: `Server/4-Security-Monitoring/README.md`, `Docker/_global/UPDATE-RUNBOOK.md`, tower `docs/updates.md`.

## What it does now
| Part | fastpi | beefy | tower |
|---|---|---|---|
| OS packages | unattended-upgrades on all origins (Debian, -updates, -security, Raspberry Pi archive, Docker client, HashiCorp, OpenTofu, CISOfy) | same with Ubuntu + ESM | not covered (Unraid) |
| Docker engine | blacklisted (`docker-ce`, `containerd.io`), waits | blacklisted, waits | n/a |
| Majors | pinned (`homelab-hold-majors.pref`) | same | n/a |
| Restarts | needrestart restarts allowlisted simple daemons only | same | n/a |
| After each run | `os-update-report.sh`: dpkg + Docker client check, downgrade + hold on failure, `os_updates_*` metrics | same, file pulled by `beefy-idle-pull` | n/a |
| Reboot | never (digest says reboot pending) | `kernel-reboot.timer` 04:40: only if flag older than 12 h, nobody streams, no keep-awake marker or hold, no night job; first run Tue 2026-12-01 | n/a |
| Plugins, Cup agent images | n/a | n/a | `bin/tower-update.sh --apply` via fastpi `tower-update.timer`, once a day, only while awake (never wakes tower), 24 h cool-down, check, rollback |
| Nextcloud, Unraid OS | n/a | n/a | reported only |
| Own images | `rebuild-local.conf` now lists Claude-Mockups answer-inbox; a test fails for any compose `build:` missing from the list (weekly, Sunday) | | |

- Alerts: `OsUpdateFailed` Telegram; `OsUpdatesInstalled`, `OsUpdateWaiting`, `OsRebootPending`, `OsServicesRestartPending`, `OsUpdateReportStale` digest only (`rules/os-updates.yml`). Tower excluded from `AutoUpdateNotRunning`.
- Rollback: restore `52unattended-upgrades-local` from `/var/backups/os-updates/2026-11-30/` (both hosts), remove pin, needrestart conf and drop-in, `daemon-reload`; beefy also `disable --now kernel-reboot.timer`; tower `systemctl --user disable --now tower-update.timer`.

## Done-list
- ✅ OS packages, engine blacklist, pins, needrestart, post-run check (fastpi 7d09e30 716e161 1ac45a5 0d445dd ef111d5 bfd044f, beefy b36d0e5 143a74c)
- ✅ beefy `kernel-reboot.timer` (dry run both branches)
- ✅ Tower plugins + Cup images updater (tower 725e77b 57ed5c5)
- ✅ Own-image rebuild list guard
- ✅ Real runs: beefy 04:34, fastpi 05:15, both `run_ok 1`; tests 29/29, 14/14, 64/64, 33/33; verifier 7/7
- 📋 Bump tool for pinned tags, digest pins, base images, lockfiles: research only, waits for the owner's pick (roadmap)
- 📋 Rust/Python/JS lockfile bumps + rebuild + deploy: part of the bump tool
- ✋ Docker engine 29.10.1 waits on fastpi and beefy; fastpi afterwards restarts Docker-socket containers (attended, restarts the edge)

## Open questions
In the roadmap: bump tool, Docker engine on beefy, tower updater vs tower.md.

## Decisions
- 2026-11-30: own images rebuild weekly, not the night after their base moves (owner).
- 2026-11-30: needrestart keeps restarting the allowlisted simple daemons after updates (owner).
- 2026-11-22 owner: automate OS, program, compose, image, own-software and base-image updates.
- 2026-11-30 owner (backlog): beefy may reboot itself at 04:40 when nobody streams; major upgrades are prepared and reported only, applied attended.
- 2026-11-30 batch: edge components stay prepare-only (machine.md). Scripts are bash (fastpi had too little RAM for a Rust build): revisit when the bump tool is built.
- Bump tool research (⭐ extend `auto_update.py` + `cargo update`, `uv lock --upgrade` with `exclude-newer`, `npm update` with `min-release-age` in the weekly rebuild slot; runner-up Updatecli; not a fit: Dependabot CLI, regctl, WUD, Diun, Cup): report `~/backups/batch-2026-11-30/report-updates.md`.
