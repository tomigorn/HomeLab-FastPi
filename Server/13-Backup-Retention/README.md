# 13 - Backup retention

`~/backups/pre-update` (written by `Docker/_global/scripts/update-project.sh`, one `<date>/<project>/` per update run) is pruned daily. Owner decision 2026-12-23 (`docs/specs/bug-hunt-attended.md` FB-35).

| Part | What |
|---|---|
| Rule | delete a `<date>/<project>` older than 30 days (newest mtime inside); always keep the newest per project; empty date folders are removed; `pending/` is never touched |
| Script | `Docker/_global/scripts/prune-backups.sh [--dry-run] <root>` (`KEEP_DAYS`, default 30); never follows symlinks, stays on the filesystem (`find -xdev`, `rm --one-file-system`), only units directly below the root |
| Timer | `fastpi-backup-retention.timer`: daily 22:40 Europe/Zurich, `Persistent=false`; service runs as root (some backups belong to container uids) from the root copy `/usr/local/libexec/fastpi/prune-backups.sh` |
| Install | `bash Server/13-Backup-Retention/install.sh` |
| Check | `systemctl list-timers 'fastpi-backup-retention*'`, `journalctl -u fastpi-backup-retention -n 20` (last line `SUMMARY ... delete=N bytes=B`) |
| What would it do | `sudo bash /usr/local/libexec/fastpi/prune-backups.sh --dry-run ~/backups/pre-update` |
| Test | `Docker/_global/scripts/test_prune_backups.sh` |
