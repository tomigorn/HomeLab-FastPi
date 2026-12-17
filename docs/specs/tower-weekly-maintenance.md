# Tower weekly maintenance wake

Status: 🔨 built and verified with a real wake 2026-12-17, first scheduled run Sat 2026-12-19 03:20.

tower sleeps for weeks. Its nightly `backup-local`, the updater and the hourly flash backup only run while it is awake: the last backups were 2026-12-01. A fastpi timer wakes it once a week, holds it awake until those jobs reported done, then lets `idle-shutdown` power it off.

## What it does

| Step | How |
|---|---|
| Timer | `tower-maintenance.timer` (fastpi user timer) Sat 03:20 Europe/Zurich, no catch-up (`Persistent=false`) |
| Wake | already up (direct ssh) → nothing; else `POST http://192.168.1.2:9002/wake` with `X-Wake: 1` (the Waker, Tower-Waker README), then waits up to 10 min for ssh and `/mnt/disk1` mounted |
| Hold | creates `/boot/config/no-autoshutdown` (only if absent; only a file it made is removed again) |
| Jobs | runs `tower-update.sh --apply` and `tower-flash-backup.sh` itself; waits for `backup-local` (User Scripts, every 30 min) |
| Release | removes the inhibit; idle-shutdown powers tower off after its usual 15 min idle + 30 min SMR HDD settle |
| Cap | 2 h from the start, then it gives up, releases and reports failure |
| Failure | one Telegram line (`notify.sh action`): `tower weekly maintenance FAILED: <steps> not done` |
| Safety net | `ExecStopPost=tower-maintenance.sh --release` removes an inhibit it set even when the service is killed |

Done-signals:

| Job | Done when |
|---|---|
| backup-local | tower's `log.txt` (`/tmp/user.scripts/tmpScripts/backup-local/`) has a line dated today `=== ok in` or `backup for <today> already complete`, the dumps `db/nextcloud-<today>.sql.gz` and `db/globals-<today>.sql.gz` and the trees `nextcloud/<today>`, `appdata/<today>` exist on `/mnt/disk1/backup`, and no `rsync` runs |
| flash backup | `~/backups/tower-flash/<today>` exists |
| updater | `~/.local/state/tower-update/done-day` is today and `tower-update.sh --apply` exited 0 (a failed updater counts as reported: the run ends and the step shows as failed) |

Metrics (`/var/lib/node-exporter/textfile/tower_maintenance.prom`): `tower_maintenance_last_run_timestamp_seconds`, `..._last_success_timestamp_seconds` (kept on failure), `tower_maintenance_last_result` (1 ok, 0 failed), `tower_maintenance_duration_seconds`, `tower_maintenance_step_ok{step=wake|backup_local|flash_backup|update}`.

Alerts (`grafana/prometheus/rules/tower-maintenance.yml`, test `tests/tower-maintenance_test.yml`): `TowerMaintenanceStale` (no success for 8 days), `TowerMaintenanceNeverRan` (metric absent for 8 days).

Slot: Sat 03:20 is after the 03:10 auto-update and before 03:35 apt, 03:40 code scan and beefy's 03:55 wake; nothing at 02:00-03:00 (DST). tower being up around 04:05 also lets the fastpi security scans read it.

## Done-list

- [x] Test first: `bash Docker/Tower-Waker/tests/test-maintenance.sh` (26 checks: wake, hold, wait, release, cap, failure, yesterday's backup, dry run, `--release`)
- [x] `scripts/tower-maintenance.sh`, `.service`, `.timer`; timer installed and enabled
- [x] Rule + `promtool` test; Prometheus reloaded with HUP
- [x] README, night schedule, CUSTOMIZATIONS, post-update check
- [x] SMART attribute 230 on tower's `sdd`: checked, no monitoring uses it (README "tower SSD SMART attribute 230")
- [x] `--dry-run` against the awake tower 2026-12-17: all three jobs ok today
- [x] Real wake 2026-12-17: tower asleep 11:37 → up 11:39 → inhibit set → backup-local ok line 12:00 → inhibit removed (23 min, `last_result 1`) → tower powered off by idle-shutdown by 12:15

## Decisions

- 2026-12-17 owner (broad OK, "fix any bugs, no need to ask, best practice"): weekly wake, hard cap 2 h, Telegram on failure only, 8-day alert.
- 2026-12-17 bash, not Rust: the sibling tower scripts (`tower-flash-backup.sh`, `tower-update.sh`) are bash with bash tests; the logic is a poll loop over three checks.
- 2026-12-17 user timer on fastpi (like the flash backup and the updater): needs `pi`'s ssh keys and `notify.sh`.
- 2026-12-17 the updater applies new Cup agent images only after its 24 h cool-down: a weekly run sees a new digest one week and applies it the next. Accepted (rollback-safe, once a week is the point).
- 2026-12-17 known, not changed (tower's own script, deploy needs a separate OK): `backup-local`'s once-a-day guard treats an existing dated tree plus the DB dump as complete, so a run interrupted during rsync would not be redone the same day. The maintenance wake is stricter: it also needs today's ok line in the log and no rsync running.
