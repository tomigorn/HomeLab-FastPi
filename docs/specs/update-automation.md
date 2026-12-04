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
| Version bumps | `auto_update.py --bump` Sun 00:47: newer tags + digest pins in compose, newer base tags of own builds, `cargo update` / `npm update` / `uv lock --upgrade`; release age images 3 days, lockfiles 7; applied for `auto` rows and own builds (checks, tests, rollback, local commit), edge / notify / majors / other repos prepared or reported with the edit; results as lines in the 19:00 digest | same (copy of `version_bump.py`), Sun 04:27 in the window, file pulled by `beefy-idle-pull` | n/a |
| Docker Hub login | before each bump and auto-update run: `secrets/dockerhub.env` token → `skopeo login` + `docker login`; today a stored `docker login` of pi (`stored`) | no token yet: anonymous (✋ owner adds a read-only token) | n/a |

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
- ✅ Version-bump results in the 19:00 digest: section "⬆️ Version bumps and Docker engine" (last 30 h, one line per bump, majors and prepared ones with the edit), `VersionBumpNotRunning`; beefy's file pulled by `beefy-idle-pull` (2026-12-04)
- ✅ Engine-update result in the digest (same section, when not `current`), `DockerEngineUpdateNotRunning`; `docker_engine_update_beefy.prom` pulled by `beefy-idle-pull` (2026-12-04)
- ✅ Docker Hub login: `registry_login` in `version_bump.py`, called by bump and nightly auto-update on both hosts; `version_bump_registry_auth{mode}`, 🔑 digest line when anonymous or failed (2026-12-04)
- ✅ Lockfiles wait 7 days (`BUMP_LOCK_MIN_AGE_DAYS`), images stay at 3 (2026-12-04)
- ✅ No lockfile downgrades: cargo 1.100's `deny` gate re-resolved Avatar-Picker "as of 7 days ago" (tokio 1.54.1 → 1.28.2, mio 1.2.5 → 0.8.11; also with 3 days); now only the gated upgrades are applied with `--precise`, any downgrading result is refused (2026-12-04)
- ✅ npm lockfile path proven on beefy (dry run: `home-placeholders/package-lock.json` ws 8.23.0 → 8.23.1, npm `min-release-age`)
- ✋ beefy Docker Hub token: owner creates a read-only personal access token and puts it in beefy `~/Projects/Docker/_global/secrets/dockerhub.env` (mode 600); fastpi optional (it uses pi's stored `docker login`)
- ✋ Docker engine 29.10.1: beefy attended in phase 2 of the 2026-11-30 batch (afterwards automatic); fastpi by hand, then restart the Docker-socket containers (attended, restarts the edge)

## Open questions
None.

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
- 2026-12-04 owner: extend our own scripts (not Renovate, not Updatecli); edge components and majors prepare-only.
- 2026-12-04 batch: lockfiles wait 7 days, images keep 3: hijacked package releases are usually found and pulled within days, while image tags come from the publishers' own CI (Renovate's `minimumReleaseAge` practice; npm's unpublish window is 3 days).
- 2026-12-04 batch: Docker Hub token in a gitignored `secrets/dockerhub.env` per host (read-only access token, its own pull limit per account), logged in at every run with `--password-stdin` (never in argv or logs). fastpi's existing pi `docker login` is used as is (`stored`, skopeo reads `~/.docker/config.json`); it is not copied to beefy (a personal login with more than read rights does not belong on a second host).
- 2026-12-04 batch: digest lines in the existing 19:00 digest (a section like "Leaving the server"), not a new message; 30 h window, so beefy's 04:27 / 04:44 results show the same evening and a run shows only once.
- 2026-12-04 batch: cargo's age gate stays `deny` (the only other value, `allow`, ignores it) but serves only as the list of approved upgrades, applied one by one with `--precise`; npm and uv results that downgrade are refused (they have no such step here).
- 2026-12-04 batch: `version_bump.prom` has no HELP/TYPE lines, so beefy's copy can sit next to fastpi's and `beefy-idle-pull` can require `host="beefy"` for the shared family.
