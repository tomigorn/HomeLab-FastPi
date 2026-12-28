# Backups on tower's HDD

Owner OK 2026-12-28 ("as you suggest"): fastpi and beefy back up to tower's 6 TB HDD instead of each other; tower's own off-machine copy stays on fastpi.

## Why
beefy's nightly backup put 65 GB onto fastpi's SSD in one night (2026-12-28). tower's HDD (WD Red 6 TB, Unraid `disk1`) was 3 % used.

## What it does
| Part | What |
|---|---|
| Storage | tower `/mnt/disk1/restic/{fastpi,beefy}` (array disk, no parity) |
| REST server | tower Docker stack `backup-rest` (`HomeLab-Unraid-Tower` `boot/config/scripts/stacks/backup-rest`): `restic/rest-server` pinned by digest, `--append-only --private-repos`, TLS (own cert, pinned by the clients), logins `fastpi` and `beefy`, port 8009; DOCKER-USER: only fastpi (192.168.1.2) and beefy (192.168.1.102) |
| Backups | fastpi 04:06 → `rest:https://192.168.1.101:8009/fastpi/`; beefy 04:26 → `…/beefy/` (beefy's restore test Wed 04:02 reads it too) |
| Retention, prune, check | from fastpi over SFTP as root with a dedicated key (`restrict`, `internal-sftp`): fastpi's own in `backup.sh` after its backup, beefy's in `beefy-repo-maint` 05:07, unchanged rules |
| Awake | fastpi wakes tower at 03:55 (`tower-backup-wake.timer`) and writes a window end (06:00) to `/var/local/backup-window-until`; tower's idle-shutdown counts it as busy until then, and REST connections on 8009 as busy too |
| Migration | both repos copied with their history (beefy's 39 GB from fastpi, fastpi's from beefy), `restic check` on the copies, then the clients switched; old copies kept 2 weeks (fastpi `/var/lib/beefy-backup`, beefy `~/backups/fastpi-restic`), deleted after the owner's yes |
| Stays | tower's flash and Nextcloud DB copies on fastpi; `~/backups/pre-update` on fastpi |

Note: fastpi holds root on tower (it administers it), so append-only protects against beefy, not against fastpi itself.

## Done-list
- REST server on tower up, both logins work, a third login and another IP are refused
- Copies pass `restic check`, same snapshot list as the originals
- fastpi backup and beefy backup run against tower (by hand, then the first night), retention runs over SFTP, metrics and alerts unchanged (`BackupStale`, beefy-backup.prom)
- tower stays awake 03:55–06:00 and through running backups, sleeps afterwards
- Tests updated: fastpi `test_backup.sh`, `test_beefy_repo_maint.sh`; beefy `test_beefy_backup.sh`; tower idle-shutdown
- Docs: fastpi `Server/5-Backup/README.md`, night schedules (fastpi, beefy), beefy `Server/10-Backup.md`, tower README

## Decisions
- 2026-12-28 owner: tower for both backups (fastpi replaces beefy as target, beefy replaces fastpi), append-only for both, tower woken nightly, history copied and old copies kept 2 weeks, the unused NVMe left alone.
