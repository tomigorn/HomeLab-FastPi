# 5 - Backups: fastpi and beefy → tower

restic, encrypted, deduplicated: every nightly snapshot is a complete restore point that only stores what changed ("forever incremental", no full/incremental chain). Since 2026-12-28 both repos live on tower's 6 TB HDD ([spec](../../docs/specs/backups-on-tower.md)); tower's own off-machine copies (flash, Nextcloud DB) stay on fastpi.

| When | Job | Host |
|---|---|---|
| 03:55 | `tower-backup-wake` (user timer): wakes tower, window until 06:00 (`Docker/Tower-Waker/scripts/tower-backup-wake.sh`) | fastpi |
| 04:06 | `fastpi-backup` → tower | fastpi |
| 04:26 | `beefy-backup` → tower (`HomeLab-BeefyServer` `Server/10-Backup.md`) | beefy |
| 05:07 | `beefy-repo-maint`: retention of beefy's repo (over SFTP) | fastpi |
| Tue 04:33 | `fastpi-restore-test`: both repos, every fastpi DB | fastpi |
| Wed 04:02 | `beefy-restore-test`: every beefy DB (beefy `Server/10-Backup.md`) | beefy |

## Server on tower (append-only)

| What | Detail |
|---|---|
| Server | tower stack `backup-rest` (`HomeLab-Unraid-Tower` `boot/config/scripts/stacks/backup-rest/up.sh`): `restic/rest-server:0.15.0` (digest pinned), `--append-only --private-repos`, TLS, `192.168.1.101:8009`; DOCKER-USER: only fastpi and beefy (`firewall.sh`, also from `/boot/config/go`). Clients can add snapshots, never delete them (a login sees only its own repo) |
| Repos | `/mnt/disk1/restic/fastpi`, `/mnt/disk1/restic/beefy` (array HDD, no parity) |
| Logins / TLS | tower `/boot/config/backup-rest/{htpasswd,tls.crt,tls.key}` (bcrypt `fastpi`, `beefy`; P-256 cert, 10 years, pinned as `/root/.config/restic/tower-rest.crt` on fastpi and beefy); passwords `tower-rest-fastpi.pass` (fastpi), `tower-rest.pass` (beefy) |
| Maintenance | forget / prune / check from fastpi over SFTP: key `/root/.config/restic/tower_ed25519`, on tower `restrict,from="192.168.1.2",command="internal-sftp -d /mnt/disk1/restic"`; host key pinned in `tower_known_hosts`. fastpi holds root on tower anyway, so append-only protects against beefy, not fastpi |
| Awake | tower's idle-shutdown counts the window file `/var/local/backup-window-until` and connections on 8009 as busy |
| Setup | `./setup-tower-repos.sh` as pi with tower and beefy awake (cert, logins, maintenance key; idempotent, prints no secret), then on tower `bash /boot/config/scripts/stacks/backup-rest/up.sh` |
| Checks | Wednesday `check --read-data-subset=1/10`; the first Wednesday of the month `check --read-data` (every pack, owner 2026-12-28) |
| Old copies | until 2027-01-11: fastpi `/var/lib/beefy-backup/beefy` (with `beefy-backup-rest.service` stopped) and beefy `~/backups/fastpi-restic`; then deleted after the owner's yes |

## fastpi → tower

 `backup.sh` runs as root via `fastpi-backup.timer` at 04:06 (tower woken at 03:55; unreachable = skipped, status 2). Limit 18 min.

| What | Detail |
|---|---|
| Repo | `rest:https://192.168.1.101:8009/fastpi/` (login `fastpi`); retention over `sftp:root@192.168.1.101:/mnt/disk1/restic/fastpi` |
| Password | `/root/.config/restic/fastpi.pass` (root 600). **Keep a copy off fastpi (password manager); without it the backup is unreadable** |
| Retention | 7 daily, 4 weekly, 6 monthly; prune Sunday; checks as above |
| Metrics | `backup.prom` (textfile): last success, status (1 ok, 0 failed, 2 skipped: tower asleep, 3 skipped: a backup already running; a second run never touches the running one's stage), bytes, errors. Alert `BackupStale` > 36 h |
| Restore test | `restore-test.sh` via `fastpi-restore-test.timer`, every Tuesday 04:33 (see below) |
| Install | `./install.sh` (restic 0.19.1 and rest-server 0.15.0 pinned by sha256, scripts to `/usr/local/sbin/`, units, timers) |
| Binary updates | restic is hand-installed from GitHub releases (pin + sha256 in `install.sh`); tower's rest-server image is pinned in its `up.sh` |
| Tests | `./test_backup.sh` (what is backed up, `backup.sh --list`; lock and stage of a second run), `./test_restore_test.sh`, `./test_beefy_repo_maint.sh` |

### Contents (`./backup.sh --list`)
- Consistent dumps: Authentik Postgres (`pg_dump -Fc`), SQLite `.backup` of Home Assistant recorder + zigbee, Grafana, Audiobookshelf, Stonks, wg-easy, CrowdSec, Audiobook-Requests, SABnzbd history, Prowlarr (mouse), WG-Chores v2. Restored under `/var/lib/fastpi-backup-staging/{dumps,sqlite/<original path>}` inside the snapshot; the live DB files are excluded.
- `/home/pi/Projects` (compose, `.env`, `secrets/`, Traefik acme + dynamic config, HA config), `/home/pi/notes` (private notes, own git repo), landingpage, Unraid repo, `~/.ssh`, `~/.claude` rules + skills + memory
- `/etc`: ssh, sudoers.d, sysctl.d, iptables, docker, systemd/system, fstab, cron.d, hosts
- `/var/lib/security-scan` (no trivy cache), CrowdSec config, AdGuard data (no querylog), Portainer data
- Audiobook downloaders on the Seagate disk: `/mnt/seagate-red/qbittorrent/config` (torrent list + resume data, settings) and `/mnt/seagate-red/sabnzbd/config` (no unfinished `Downloads/`, no logs), since 2026-10-25; `/mnt/seagate-red/prowlarr/config` (no logs), since 2026-10-29
- Since 2026-11-25: WG-Chores v2 volume `wg-chores-v2_wg-chores-v2-data` (DB as `.backup`, plus `secret.key`, `vapid.key`, pre-upgrade DB copies); before that only the dead v1 volume was listed
- Since 2026-10-29: `~/backups/tower-flash` (tower's `/boot/config` copies), volumes `mouse_mousehole`, `mouse_port-updater-data`, `mouse_gluetun-data`, Alertmanager data (silences), `/var/lib/abr-bar`
- Not backed up: InfluxDB and Prometheus data (3.5 GB + 1.6 GB, metrics only), media, downloads, images, the rest of `~/backups` (one-off copies), LoyaltyCards volumes, beefy's repo (`/var/lib/beefy-backup`)

Size 2026-10-29: nightly snapshot 1.4 GiB; repo 1.5 GiB after the one-off `pre-trixie` snapshot (55 GiB) was forgotten and pruned (30 GiB freed). Nightly growth is mostly the HA recorder DB.

### Database inventory (2026-11-25)
Restore-tested = the weekly test restores the latest backup into a scratch dir or a throwaway container and checks it (see "Weekly restore test").

| DB | Service | Engine | In backup | Restore-tested |
|---|---|---|---|---|
| authentik | Authentik | Postgres | yes (`pg_dump -Fc`) | yes (throwaway postgres, user/group/app counts) |
| home-assistant-recorder, home-assistant-zigbee | Home Assistant | SQLite | yes (`.backup`) | yes |
| wg-easy | wg-easy | SQLite | yes | yes |
| audiobookshelf | Audiobookshelf | SQLite | yes | yes |
| stonks | Stonks | SQLite | yes | yes |
| grafana | Grafana | SQLite | yes | yes |
| crowdsec | CrowdSec | SQLite | yes | yes |
| wg-chores-v2 | WG-Chores v2 | SQLite | yes | yes |
| audiobook-requests | Audiobook-Requests | SQLite | yes | yes |
| sabnzbd-history | SABnzbd | SQLite | yes | yes |
| prowlarr-mouse | Prowlarr (mouse) | SQLite | yes | yes |
| navidrome | Navidrome | SQLite | yes (since 2026-11-25; before only as a raw file copy) | yes |
| portainer.db | Portainer | BoltDB | yes (raw file, volume copied) | no (no Bolt tool here; only the file restore is covered) |
| sessions.db | AdGuard | SQLite | yes (raw file; `stats.db` excluded) | no (sessions only) |
| influxd (bolt, sqlite, tsm) | InfluxDB | Influx | no (metrics only, decision above) | no |
| TSDB | Prometheus | TSDB | no (metrics only) | no |
| `app.db`, pb_data `data.db` | LoyaltyCards, LoyaltyCards-Sync | SQLite, PocketBase | no (decision above, owner to confirm) | no |
| `wg-chores.db` | WG-Chores-Demo | SQLite | no (demo) | no |

### Restore
```bash
sudo -i
export RESTIC_PASSWORD_FILE=/root/.config/restic/fastpi.pass RESTIC_REPOSITORY=sftp:root@192.168.1.101:/mnt/disk1/restic/fastpi  # leak-check: ok
export SSHC='ssh -i /root/.config/restic/tower_ed25519 -o IdentitiesOnly=yes -o UserKnownHostsFile=/root/.config/restic/tower_known_hosts root@192.168.1.101 -s sftp'
restic -o sftp.command="$SSHC" snapshots
restic -o sftp.command="$SSHC" restore latest --target /restore --include /home/pi/Projects --include /var/lib/fastpi-backup-staging
```
- Authentik: `docker exec -i authentik-postgresql pg_restore -U authentik -d authentik --clean --if-exists < /restore/var/lib/fastpi-backup-staging/dumps/authentik.pgdump` (list first with `pg_restore -l`)
- SQLite DB: stop the container, copy `/restore/var/lib/fastpi-backup-staging/sqlite/<original path>` over the original, delete its `-wal`/`-shm`
- A single file: `restic … restore latest --target /restore --include <path>`

Fresh fastpi (key and password lost with it): use the password from the password manager, create a new key, add it to tower's `authorized_keys` (`HomeLab-Unraid-Tower` `boot/config/ssh/root/authorized_keys`, same restricted line) and run the commands above.

## beefy → tower (append-only)

beefy pushes at 04:26 to the REST server on tower (login `beefy`, own repo only); it can add snapshots, never delete or overwrite them. A compromised beefy cannot wipe its history.

| What | Detail |
|---|---|
| Repo | `rest:https://192.168.1.101:8009/beefy/`; on tower `/mnt/disk1/restic/beefy` |
| Keys | two restic keys: fastpi `/root/.config/restic/beefy-repo.pass` (**keep a copy in the password manager**), beefy its own |
| Retention | `beefy-repo-maint.sh` (05:07, user `beefy-backup`, password, SFTP key and tower's host key via `LoadCredential=`; network only for SFTP; metric written to `/var/lib/beefy-repo-maint/`, published by a root `ExecStopPost`): `forget --keep-within 30d --keep-daily 7 --keep-weekly 4 --keep-monthly 6`, prune Sunday, checks as above |
| Future-dated snapshots | beefy picks snapshot times itself (`restic backup --time`). Any snapshot (any host) more than 1 h ahead, or with an unreadable time: forget and prune are refused, `beefy_backup_future_snapshots` > 0, alert `BeefyBackupSnapshotInFuture` (Telegram + email, any time). Such snapshots never count as the newest |
| Metrics | `beefy-backup.prom`, read from the repo itself: newest snapshot time/bytes, count, future-dated count, repo bytes (`restic stats --mode raw-data`), maint status; every value checked numeric. Alerts `BeefyBackupStale` (> 36 h), `BeefyBackupRepoMaintFailed`, `BeefyBackupSnapshotInFuture`; beefy pages failures itself (Telegram) |
| Contents | beefy `Server/10-Backup.md` (`beefy-backup.sh --list`); the track-cleanup undo copies are left out (2026-12-28) |

```bash
sudo -i
export RESTIC_REPOSITORY=sftp:root@192.168.1.101:/mnt/disk1/restic/beefy RESTIC_PASSWORD_FILE=/root/.config/restic/beefy-repo.pass  # leak-check: ok
SSHC="ssh -i /root/.config/restic/tower_ed25519 -o UserKnownHostsFile=/root/.config/restic/tower_known_hosts root@192.168.1.101 -s sftp"
restic -o sftp.command="$SSHC" snapshots
restic -o sftp.command="$SSHC" restore latest --target /restore --include /var/lib/beefy-backup-staging --include /srv/appdata/seerr
```
Then copy to beefy and follow beefy `Server/10-Backup.md` "Restore". tower lost: beefy's and fastpi's data are still live; set up again with `setup-tower-repos.sh`.

## Weekly restore test
`restore-test.sh` (root, never touches live data), every Tuesday 04:33 inside beefy's window. fastpi's repo: beefy asleep or the backup still running after 5 min = that part skipped (status 2). beefy's repo is local and always tested, read-only with `--no-lock` (root-owned lock files would be unreadable for rest-server and fail a concurrent beefy backup).

| Step | Fails when |
|---|---|
| `restic check --read-data-subset=5%` | any error |
| restore latest nightly (staging dumps, compose, Traefik, `Server/`, `/etc/ssh`, `/etc/systemd/system`, `/etc/iptables`) into `/var/tmp/fastpi-restore-test.*` | restore error |
| `pragma quick_check` on every staged SQLite dump | not `ok`, or no dumps |
| per DB (list `FDB_SPEC` in the script): dump present, `pragma integrity_check` (`quick_check` when the app defines its own SQL function, wg-chores), key tables have at least N rows | missing, not `ok`, too few rows |
| compare restored files with live files not modified since the snapshot | any difference |
| Authentik dump → throwaway postgres (same image, `--network none`, tmpfs, removed afterwards); users/groups/apps vs live (read-only) | restore error or 0 users |
| beefy repo: `check --read-data-subset=5%`, restore staging dumps, `/etc/fstab`, compose, Jellyfin plugin configs, DT5 keys | any error, no snapshot |
| beefy: `quick_check` of every SQLite dump; Seerr, Jellyfin, Radarr, Sonarr present | not `ok` or missing |
| beefy: DT5 dump `pg_restore -l` (throwaway container, no network); KEK JSON has a primary key | unreadable / invalid |

Per DB (fastpi and, from beefy's own test, beefy) metrics `db_restore_test_ok{host,db,engine}` (1/0) and `db_restore_test_last_success_timestamp_seconds{...}`, written without TYPE/HELP (node-exporter rejects a family typed in one textfile and untyped in another; beefy's copy is `beefy_restore_test.prom`). Alerts (`Docker/grafana/prometheus/rules/restore-tests.yml`): `DbRestoreTestFailed` (ok 0), `DbRestoreTestStale` (ok but no success for 10 days: weekly run, one missed week plus 3 days), `DbRestoreTestMissing` (a host reports nothing for 1 h).

Result: Telegram summary via `Docker/_global/scripts/oob-alert.sh`, metrics `backup-restore-test.prom` (`backup_restore_test_last_status` 1 ok / 0 failed / 2 fastpi part skipped, `..._last_success_timestamp_seconds`, `..._beefy_status`, snapshot ages, restore bytes and seconds). Alerts `BackupRestoreTestFailed` (status 0), `BackupRestoreTestStale` (no success for 40 days, from the monthly days). Run now: `sudo systemctl start fastpi-restore-test`. Tests: `./test_restore_test.sh`.

Proven 2026-10-25: Authentik dump restored and listed (`pg_restore -l`, 1819 entries), `traefik.yml` identical to the live file.

Limit: a compromised fastpi holds the sftp key and can delete its own repo on beefy (restic over sftp has no append-only mode; beefy's repo on fastpi is append-only). Offsite copy: still open.
