# Update automation (fastpi, beefy, tower)

Every update that can be automated runs with a check and a rollback; the owner is told in the 19:00 digest. Details: `Server/4-Security-Monitoring/README.md`, `Docker/_global/UPDATE-RUNBOOK.md`, tower `docs/updates.md`.

## What it does now
| Part | fastpi | beefy | tower |
|---|---|---|---|
| OS packages | unattended-upgrades on all origins (Debian, -updates, -security, Raspberry Pi archive, Docker client, HashiCorp, OpenTofu, CISOfy) | same with Ubuntu + ESM | not covered (Unraid) |
| Docker engine | blacklisted (`docker-ce`, `containerd.io`), by hand (an engine restart restarts the edge) | blacklisted in unattended-upgrades; `docker-engine-update.timer` 04:44: candidate 3 days old, same major, no playback, no hold, after the window jobs; check (engine version, containers back, none newly unhealthy, Jellyfin `/health`), rollback to the previous versions + Telegram | n/a |
| Majors | pinned (`homelab-hold-majors.pref`) | same | n/a |
| Restarts | needrestart restarts allowlisted simple daemons only | same | n/a |
| After each run | `os-update-report.sh`: dpkg + Docker client check, downgrade + hold on failure, `os_updates_*` metrics | same, file pulled by `beefy-idle-pull` | n/a |
| Reboot | never (digest says reboot pending) | `kernel-reboot.timer` 04:40: only if flag older than 12 h, nobody streams, no keep-awake marker or hold, no night job; first run Tue 2026-12-01 | n/a |
| Plugins, Cup agent images | n/a | n/a | `bin/tower-update.sh --apply` via fastpi `tower-update.timer`, once a day, only while awake (never wakes tower), 24 h cool-down, check, rollback |
| Nextcloud, Unraid OS | n/a | n/a | reported only |
| Own images | `rebuild-local.conf` now lists Claude-Mockups answer-inbox; a test fails for any compose `build:` missing from the list (weekly, Sunday) | | |
| Version bumps | `auto_update.py --bump` Sun 00:47: newer tags + digest pins in compose, newer base tags of own builds, `cargo update` / `npm update` / `uv lock --upgrade`; 3-day release age; applied for `auto` rows and own builds (checks, tests, rollback, local commit), edge / notify / majors / other repos prepared or reported | same, Sun 04:27 in the window | n/a |

- Alerts: `OsUpdateFailed` Telegram; `OsUpdatesInstalled`, `OsUpdateWaiting`, `OsRebootPending`, `OsServicesRestartPending`, `OsUpdateReportStale` digest only (`rules/os-updates.yml`). Tower excluded from `AutoUpdateNotRunning`.
- Rollback: restore `52unattended-upgrades-local` from `/var/backups/os-updates/2026-11-30/` (both hosts), remove pin, needrestart conf and drop-in, `daemon-reload`; beefy also `disable --now kernel-reboot.timer`; tower `systemctl --user disable --now tower-update.timer`.

## Done-list
- ✅ OS packages, engine blacklist, pins, needrestart, post-run check (fastpi 7d09e30 716e161 1ac45a5 0d445dd ef111d5 bfd044f, beefy b36d0e5 143a74c)
- ✅ beefy `kernel-reboot.timer` (dry run both branches)
- ✅ Tower plugins + Cup images updater (tower 725e77b 57ed5c5)
- ✅ Own-image rebuild list guard
- ✅ Real runs: beefy 04:34, fastpi 05:15, both `run_ok 1`; tests 29/29, 14/14, 64/64, 33/33; verifier 7/7
- ✅ Bump tool `version_bump.py` (`auto_update.py --bump`): tags, digest pins, own base tags, lockfiles with release-age gate; tests 33/33 + auto_update 56/56 (beefy 53/53); dry runs fastpi and beefy (lists bumps with ages, changes nothing); timers fastpi Sun 00:47, beefy Sun 04:27
- ✅ Rust/JS/Python lockfile bumps in a throwaway build (cargo 1.100 `min-publish-age`, npm 11.10 `min-release-age`, uv `exclude-newer`), deployed through `rebuild_local.py`
- ✅ beefy `docker-engine-update.timer` 04:44 (tests 50/50, real `--check`: 29.10.0 -> 29.10.1, rollback 29.10.0; no install)
- 📋 Version-bump results in the 19:00 / Monday digest (`version_bump.prom` is written, not pulled or alerted yet; beefy's file not pulled to fastpi)
- 📋 npm lockfile path not proven against the registry: the dry runs hit Docker Hub's anonymous rate limit before `node:26-alpine` (Cargo path proven on fastpi, cargo 1.100)
- 📋 Engine-update result in the digest: beefy writes `/var/lib/os-updates/docker_engine_update.prom`, `beefy-idle-pull` copies only `os_updates.prom`
- ✋ Docker engine 29.10.1: beefy attended in phase 2 of the 2026-11-30 batch (afterwards automatic); fastpi by hand, then restart the Docker-socket containers (attended, restarts the edge)

## Open questions
Digest wiring for version bumps and engine updates (next batch); skopeo Docker Hub login (next batch).

## Decisions
- 2026-11-30 owner: bump tool = extend our own `auto_update.py` (not Renovate, not Updatecli) with native lockfile tools and a release-age wait, weekly; automerge only when tests and the post-update check pass; edge components and majors prepare-only.
- 2026-11-30 owner: Docker engine updates automatically on beefy in the night window with check and rollback; fastpi stays by hand.
- 2026-11-30 batch: release age 3 days (image created date; a digest pin from first sight; lockfiles by the tools' own gates). Python minor steps (3.12 -> 3.13) count as majors (PEP 387 removes APIs in minors). Engine updater is bash like `kernel-reboot` (same pattern, apt/dpkg calls).
- 2026-11-30 batch: `skopeo` installed on beefy for tag lists (Ubuntu package).
- 2026-11-30 batch: lockfiles are updated in a throwaway `docker buildx build` (tar output, repo untouched); beefy with the host network, like its compose builds.
- 2026-11-30: own images rebuild weekly, not the night after their base moves (owner).
- 2026-11-30: needrestart keeps restarting the allowlisted simple daemons after updates (owner).
- 2026-11-22 owner: automate OS, program, compose, image, own-software and base-image updates.
- 2026-11-30 owner (backlog): beefy may reboot itself at 04:40 when nobody streams; major upgrades are prepared and reported only, applied attended.
- 2026-11-30 batch: edge components stay prepare-only (machine.md). Scripts are bash (fastpi had too little RAM for a Rust build): revisit when the bump tool is built.
- Bump tool research (⭐ extend `auto_update.py` + `cargo update`, `uv lock --upgrade` with `exclude-newer`, `npm update` with `min-release-age` in the weekly rebuild slot; runner-up Updatecli; not a fit: Dependabot CLI, regctl, WUD, Diun, Cup): report `~/backups/batch-2026-11-30/report-updates.md`.
- 2026-12-01 owner: tower fault closed (cause was the PSU, board kept), so the tower updater keeps applying.
- 2026-12-01 owner: skopeo gets a Docker Hub login (next batch, anonymous limit was used up); version-bump and engine-update lines go into the digest (next batch).
- 2026-12-01: Docker engine 29.10.1 installed on fastpi and beefy.
