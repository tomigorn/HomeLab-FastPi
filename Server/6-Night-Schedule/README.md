# 6 - Night schedule on fastpi

All recurring jobs run 22:00-06:00 (low tariff), nothing 02:00-03:00 (DST), times `Europe/Zurich`. The live pollers stay live: monitoring, dead-man pings, scrapes, dynamic DNS, `security-access` (5 min), `security-av-hits` (15 min), `container-exporter`, `authentik-app-cache`, `usage-collector`, `beefy-night-downloads-poll`, `beefy-night-jobs-poll` (5 min each, only while beefy is up), `miniflux-feed-sync` (5 min).

| Job | Was | Now |
|---|---|---|
| `security-code-scan` | hourly :17 | daily 03:40 (SBOM budget 20 Docker Hub + 100 others per run) |
| `apt-daily` | 06/18 h + ≤12 h | 03:35 (+≤5 min) |
| `apt-daily-upgrade` | 06:00 + ≤60 min | 05:15 (+≤5 min) |
| `man-db` | daily + ≤12 h | 05:25 |
| `systemd-tmpfiles-clean` | 1 day after boot | 05:28 |
| `/etc/crontab` cron.daily / weekly (Sun) / monthly (1st) | 06:25 / 06:47 / 06:52 | 05:32 / 05:44 / 05:46 (rkhunter, chkrootkit stay daily) |
| `security-av` | 04:20, 05:40, 06:40 | 04:20, 05:40, 05:50 |
| `clamav-hostscan` (whole-host ClamAV, `Docker/antivirus/README.md`) | Sun 01:30, ran ~12 h into the day | timer 22:30 nightly, scans only 22:00-06:00 and all day Sunday, idle priority, resumes where it stopped (one pass a week, ~289 000 files; stops at 06:00 without waiting for 02:00-03:00, DST-safe) |
| `tower-maintenance` | new | Sat 03:20: wakes tower, holds it awake until backup-local, flash backup and updater reported (cap 2 h), then idle-shutdown powers it off; Telegram only on failure (`Docker/Tower-Waker/README.md` "Weekly maintenance") |
| `fastpi-restore-test` | new | every Tuesday 04:33, inside beefy's 03:58-04:45 window, never wakes beefy (`Server/5-Backup/README.md` "Weekly restore test") |
| `fastpi-speedtest` | new | 04:55 nightly, measures at most every 6 days and only while beefy sleeps (`Server/11-Speedtest/README.md`) |
| `fastpi-auto-reboot` | new | Sun 04:30: reboots fastpi only when required and nothing runs (batch, Claude active, backup, apt, build), boot check + Telegram after (`Server/12-Auto-Reboot/README.md`) |
| `beefy-repo-maint` | new | 05:07 daily: retention of beefy's backup repo on tower over SFTP (beefy not needed), prune Sunday, check Wednesday (`Server/5-Backup/README.md` "beefy → tower") |
| `tower-backup-wake` (user) | new 2026-12-28 | 03:55: wakes tower for the backups and holds it until 06:00 (`Server/5-Backup/README.md`, spec `docs/specs/backups-on-tower.md`) |
| `beefy-backup` (beefy) | new | 04:26 on beefy: backup to tower's append-only server, inside the window (`HomeLab-BeefyServer`, `Server/10-Backup.md`) |
| `beefy-chapters-wake` | new | 01:50, wakes beefy for its chapters run 01:55-03:55 only when chapters files wait (unknown or stale count: wakes); when the run ends early beefy may sleep and the 03:55 wake wakes it again (`Docker/Beefy-Waker/README.md` "Night jobs wake") |
| `beefy-pgs-wake` | new | 22:10, **disabled** until the owner arms beefy's PGS run: wakes beefy for its PGS subtitles run 22:15-01:45 only when PGS files wait; after a 22:05 downloads wake it does nothing (`Docker/Beefy-Waker/README.md` "Night jobs wake") |
| `beefy-night-downloads-wake` | new | 22:05, wakes beefy only when downloads wait for the night (`Docker/Beefy-Waker/README.md` "Night downloads wake") |
| `night-search` (beefy) | new | 04:17 on beefy: episodes aired and films released recently without a file, plus 5+5 cutoff-unmet titles, max 200 Treasure Maps searches (`HomeLab-BeefyServer`, `Docker/Movie-Downloads/README.md` "Upgrades") |
| `subtitle-check` (beefy) | new | 04:21 on beefy: subtitles changed since the last run (SSD only) checked for broken encoding, unambiguous ones repaired; findings reach the 19:00 digest through the queue-watchdog file (`beefy_watchdog.prom`, kinds `subtitle_repaired`, `subtitle_suspect`) (`HomeLab-BeefyServer`, `Docker/Movie-Downloads/README.md` "Subtitle check") |
| `network-scan` | new | 04:36 nightly: nmap of the LAN while beefy is up, ~25 s, done before the 04:55 speedtest (`Server/4-Security-Monitoring/README.md` "LAN port inventory") |
| `vl-feeder-pass` (CVE import; paused since 2026-12-18) | every 2 h, day and night | 22:30, 01:00, 03:30, 05:45 only (owner 2026-12-17: fastpi stays light 07:00-22:00); a pass starts 22:00-06:30 only and is stopped at 06:55, the next one continues; auto-reboot skips while it runs (`Docker/Vulnerability-Lookup/README.md` "Feeders") |

All fixed-time jobs on fastpi, in night order (`systemctl list-timers` is the truth):

| Time | Timer | What (doc) |
|---|---|---|
| 22:05 | `beefy-night-downloads-wake` | wakes beefy for waiting night downloads (`Docker/Beefy-Waker`) |
| 22:10 | `beefy-pgs-wake` (disabled) | wakes beefy for its PGS run 22:15-01:45 when PGS files wait (`Docker/Beefy-Waker`) |
| 22:30 | `clamav-hostscan` | whole-host ClamAV, resumable (`Docker/antivirus`) |
| 22:40 | `fastpi-backup-retention` | daily: deletes `~/backups/pre-update` entries older than 30 days, keeps the newest per project (`Server/13-Backup-Retention`) |
| 22:30 / 01:00 / 03:30 / 05:45 | `vl-feeder-pass` | (paused since 2026-12-18) CVE sources import, stopped at 06:55 at the latest (`Docker/Vulnerability-Lookup`) |
| Sun 00:47 | `version-bump` | newer tags, digest pins, own base images, lockfiles with checks and rollback (`Server/4-Security-Monitoring/auto-updates.md` "Version bumps") |
| 01:50 | `beefy-chapters-wake` | wakes beefy for its chapters run 01:55-03:55 when chapters files wait (`Docker/Beefy-Waker`) |
| 03:10 | `auto-update` | tiered image updates with rollback (`Docker/_global/UPDATE-RUNBOOK.md`) |
| Sat 03:20 | `tower-maintenance` (user) | weekly tower wake, hold until its jobs are done, cap 2 h (`Docker/Tower-Waker`) |
| 03:35 / 05:15 / 05:25 / 05:28 | `apt-daily` / `apt-daily-upgrade` / `man-db` / `systemd-tmpfiles-clean` | drop-ins in `dropins/` |
| 03:40 | `security-code-scan` | SBOMs (`Server/4-Security-Monitoring`) |
| 03:55 | `beefy-maintenance-wake` | wakes beefy for its 03:58-04:45 window (`Docker/Beefy-Waker`) |
| 04:00 | `claude-remote-restart` (user) | restarts every Remote Control session, postponed while one is busy (`Server/3-Claude-Remote-Control/README.md`) |
| every 15 min | `claude-here-reap` (user) | stops claude-here sessions: auto 8 h idle, batch after `--done` or 10:00 (`Server/3-Claude-Remote-Control/README.md`) |
| 04:02 / 04:05 (+≤3 min) / 04:10 | `security-dt` / `security-scan` / `security-image-scan` | `Server/4-Security-Monitoring` |
| Sun 04:05 | `security-audit` | `Server/4-Security-Monitoring` |
| 03:55 | `tower-backup-wake` (user) | wakes tower, backup window until 06:00 (`Server/5-Backup`) |
| 04:06 | `fastpi-backup` | restic to tower (`Server/5-Backup`) |
| 04:12 | `usage-collector` | `Docker/grafana` |
| 04:20, 05:40, 05:50 | `security-av` | `Server/4-Security-Monitoring` |
| Sun 04:30 | `fastpi-auto-reboot` | reboot only when required and idle (`Server/12-Auto-Reboot`) |
| Tue 04:33 | `fastpi-restore-test` | `Server/5-Backup` |
| 04:28 | `repo-drift` | repo-vs-live compare (`Docker/_global/scripts/README.md` "repo-drift") |
| 04:36 | `network-scan` | LAN port inventory, nmap ~25 s (`Server/4-Security-Monitoring` "LAN port inventory") |
| 05:00 | `clamav-scan` | new-files scan (`Docker/antivirus`) |
| 05:07 | `beefy-repo-maint` | `Server/5-Backup` |
| 05:07 (+≤10 min) | `crowdsec-autoupdate` | `Docker/CrowdSec` |
| Sun 05:30 | `image-cleanup` | unused images after 14 d, newest rollback tag per repo and project kept, build cache capped at 5GB disk space (`Docker/_global/UPDATE-RUNBOOK.md`) |
| 05:32 / 05:44 / 05:46 | cron daily / weekly / monthly | `/etc/crontab` |
| 05:37 | `subscription-alerts` | Telegram warnings for the due dates (`Docker/Due-Dates`) |
| 05:43 | `due-dates-mam` | `Docker/Due-Dates/README.md` |
| 05:50 | `status-exporter-daily` | certs, domains (`Docker/grafana`) |

Pollers (every few minutes, any time): `security-access`, `security-av-hits`, `beefy-idle-pull`, `beefy-night-downloads-poll`, `beefy-night-jobs-poll`, `status-exporter`, `smart-exporter` (30 min, never wakes a parked disk), `crowdsec-exporter`, `abr-bar-usage` (1 min), `due-dates` (10 min, file reads only), `avatar-sync` (only while a pick is pending), `tower-flash-backup` (user, hourly; it skips a sleeping tower, the weekly `tower-maintenance` wakes it).

`security-av` never wakes beefy or tower (`fetch_nowake`): a host the Waker sees down is skipped. beefy is held up 03:58-04:45 (`HomeLab-BeefyServer`, `Server/9-Night-Schedule.md`).

Install: `Server/6-Night-Schedule/install.sh` (drop-ins in `dropins/`, `/etc/crontab` times). Units of the security scan: `Server/4-Security-Monitoring/install.sh`. Tests: `python3 Server/4-Security-Monitoring/test_security_scan.py`.
