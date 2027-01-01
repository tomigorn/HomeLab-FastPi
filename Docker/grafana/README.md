# Grafana

Monitoring stack: Grafana, Prometheus, Alertmanager, InfluxDB, Telegraf, exporters. Grafana: https://grafana.holy-grail.ch (Holy Grail: group `homelab-admins` = GrafanaAdmin, `homelab-users` = Viewer).

## Dashboards

Provisioned from `provisioning/dashboards/*.json` into folder `Homelab`; edits to a file load within 30 s.

| Dashboard | uid | Shows |
|---|---|---|
| CrowdSec | `crowdsec-overview` | bans, attacks, bouncer and hub health (`Docker/CrowdSec/README.md`) |
| Updates & security | `updates-security` | OS/image updates, CVEs, ClamAV, rootkit/Lynis, CrowdSec versions, firing security alerts (`Server/4-Security-Monitoring/README.md`) |
| fastpi — RAM, containers & electricity | `fastpi-resources` | per-container RAM, plug power (InfluxDB), Authentik workers row, swap-in host + top 5 containers |
| fastpi — system (CPU, RAM, disk) | `rYdddlPWk` | node-exporter full view (Prometheus) |
| fastpi — Pi hardware (temperature, throttling) | `sF7d-FHZz` | Pi telemetry (InfluxDB) |
| LanguageTool — usage watch | `languagetool-watch` | LanguageTool usage; latency = answered requests only (no HTTP 499), recording rule `prometheus/rules/languagetool.yml`, test `prometheus/tests/languagetool_test.yml` |
| Homelab — morning view | `homelab-morning` | one phone-sized look: storage, downloads, requests, popular job, Jellyfin playback, backups, security, certs, domains, subscriptions, SMART, indexers (see Homelab — morning view) |
| Usage per user | `usage-per-user` | Seerr requests, Jellyfin plays, Audiobookshelf listening per user (see Usage per user) |
| CVE feed resources | `cve-feed-resources` | Vulnerability-Lookup + Miniflux containers: RAM working set and peak, swap, CPU, network, block I/O, host disk and RAM (`Docker/Vulnerability-Lookup/README.md`); test `python3 scripts/test_cve_feed_board.py` |
| Storage | `storage` | used % against each disk's limit, free until the limit, forecast (days until the limit and the SSD mover start, growth per month), size and titles per media category, beefy retention (see Storage trends) |
| AI | `ai-stats` | ai-server: tok/s per model, tokens per hour/day, model on the GPU and switches, busy/queue, VRAM, GPU load, wall power, Wh per 1,000 tokens; only datasource `prometheus-ai` (see AI stats) |

## Container and reboot alerts

`container-exporter/container_exporter.py`, every minute (`container-exporter.timer`, root), writes `container_status.prom` for node-exporter (also `container_memory_swap_bytes`, `container_memory_peak_bytes` and the counter `container_memory_major_faults_total` (cgroup `pgmajfault`: pages read back from swap or disk) per running container from cgroup v2: Telegraf's docker input has none of them) (`docker compose run` one-offs, label `com.docker.compose.oneoff=True`, are left out). Rules: `prometheus/rules/containers.yml`, `prometheus/rules/host.yml`.

| Alert | Fires when | Severity |
|---|---|---|
| `ContainerDown` | restart policy always/unless-stopped, not stopped by hand, not running for 5 min | warning |
| `ContainerRestartBlocked` | running `unless-stopped` container carries Docker's manual-stop flag for 15 min (set by `docker kill -s <SIG>`; dockerd skips it at the next boot); clear with `docker restart <c>` | warning |
| `ContainerCrashLooping` | 3+ restarts in 15 min | warning |
| `ContainerUnhealthy` | healthcheck unhealthy for 10 min | warning |
| `ContainerExporterStale` | no export for 10 min | info |
| `HostRebootedUnclean` | boot < 6 h ago, journald found a dirty journal (power loss, hard reset) | warning |
| `HostRebooted` | boot < 6 h ago, clean shutdown | info |
| `MonitoringDown` (sent by the exporter itself, Telegram) | Prometheus or Alertmanager not answering for 10 min; once, and once when back | - |

Not covered: fastpi off or offline. That needs an external dead-man's switch; `AlertingHeartbeat` is only a monthly email.

```bash
../_global/install-root-scripts.sh   # root runs a root-owned copy in /usr/local/libexec/fastpi; re-run after editing the script
sudo cp container-exporter/systemd/container-exporter.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now container-exporter.timer
python3 container-exporter/test_container_exporter.py
docker run --rm --network none --entrypoint sh -v "$PWD/prometheus":/w:ro -w /w/tests prom/prometheus:v3.16.0 -c 'promtool test rules *.yml'   # glob expands inside the container
docker exec prometheus kill -HUP 1   # reload rules
```

## Job heartbeat (no job fails silently)

Two sources, rules in `prometheus/rules/job-heartbeat.yml`, tests `prometheus/tests/job-heartbeat_test.yml`:

| Source | Covers | Metrics |
|---|---|---|
| node-exporter `--collector.systemd` (D-Bus socket mounted read-only; host user `node-exporter` uid 65044 exists because dbus-daemon resets connections from a uid without a passwd entry) | fastpi system units (service, timer, socket) | `node_systemd_unit_state{name,state}` |
| `job-heartbeat/job_heartbeat.py`, user timer `job-heartbeat.timer` every 5 min (pi on fastpi, buntu on beefy), writes `job_heartbeat.prom` to the textfile dir; beefy's file is pulled by `beefy-idle-pull` as `job_heartbeat_beefy.prom` and removed while beefy sleeps | every enabled timer's service of fastpi and beefy, system and user scope (user timers are invisible to node-exporter); beefy has no node-exporter (it sleeps, nothing is scraped) | below |

| Metric (labels `host`, `scope`, `unit`) | Meaning |
|---|---|
| `systemd_job_last_success_timestamp_seconds` | finish of the last run with result success and exit 0, or the time systemd skipped a run on the unit's own `Condition…` (nothing to do, e.g. Ubuntu's `launchpadlib-cache-clean` without a cache, 2026-12-19); kept in `~/.local/state/job-heartbeat/state.json` because systemd forgets it at reboot. A job still running when sampled is waited for up to 10 s (timers with the same `AccuracySec` start in the same second, so 1-min jobs were sampled mid-run for 25 min and paged, 2026-11-30); the heartbeat's own unit counts as succeeding while it runs |
| `systemd_job_last_result` | 1 if the last run failed, else 0 |
| `systemd_job_first_seen_timestamp_seconds` | age base for a timer that never succeeded yet |
| `systemd_job_max_age_seconds` | allowed age: longest gap between the timer's next elapses (`systemd-analyze calendar`, or `OnUnitActiveSec`) + max(15 min, a quarter of it) + `RandomizedDelaySec`; none for boot-only timers; jobs longer than their period get a fixed value in `MAX_AGE_OVERRIDE` (`clamav-hostscan.service` 60 h: the weekend scan runs Sat 22:30 → Mon 06:00, alert 2026-12-27) |
| `systemd_unit_failed` | one series per failed unit (beefy's only source for this) |
| `systemd_job_host_boot_time_seconds`, `systemd_job_updated_timestamp_seconds` (label `host`) | host boot time, last heartbeat run |

| Alert | Fires when | Severity |
|---|---|---|
| `SystemdUnitFailed` | any unit (either source) in failed state for 5 min | warning, digest only |
| `SystemdUnitFailedLong` | the same unit still failed after 24 h | warning, Telegram once |
| `JobHeartbeatStale` | last success (or first seen) older than `systemd_job_max_age_seconds` for 10 min, only once the host has been up longer than that age and its heartbeat is under 25 min old (beefy right after a wake or while asleep never pages) | warning, digest only |
| `JobHeartbeatStaleLong` | the same, with the age at least 24 h (`clamp_min(max_age, 86400)`) | warning, Telegram once |
| `JobHeartbeatCollectorBroken` | fastpi's heartbeat file not updated for 30 min | warning |
| `SystemdCollectorFailing` | node-exporter's systemd collector fails for 15 min | warning |

Route: short episodes only in the 19:00 digest (`notify: digest`); the `*Long` variants take the warning route (Telegram once per episode, muted 22:00-07:00). 24 h because the digest has then shown it once and nothing healed it; a daily job pages at its 30 h allowed age, i.e. one missed run. Test: `sudo systemd-run --unit=heartbeat-test-fail false`, then `sudo systemctl reset-failed heartbeat-test-fail.service`.

```bash
python3 job-heartbeat/test_job_heartbeat.py
mkdir -p ~/.config/systemd/user && cp job-heartbeat/systemd/job-heartbeat.* ~/.config/systemd/user/ && systemctl --user daemon-reload && systemctl --user enable --now job-heartbeat.timer
```
beefy: verbatim copy in the beefy repo (`Docker/_global/scripts/job_heartbeat.py`, units `Docker/_global/systemd/`, README "Job heartbeat"); change it here, then copy.

## Host resource alerts

`prometheus/rules/host-resources.yml` (node-exporter, job `raspberry-pi`; disks ext4/xfs/btrfs/vfat). Warning and critical use disjoint ranges.

| Alert | Fires when | Severity |
|---|---|---|
| `HostFilesystemSpaceLow` / `…Critical` | < 15% free for 30 min / < 5% for 5 min | warning / critical |
| `HostTmpFull` | `/tmp` (RAM-backed tmpfs) over 80% used for 5 min | warning |
| `HostFilesystemFillingUp` | < 40% free and both the 6 h and the 2 h trend hit 0 within 24 h, for 1 h; a one-time jump (beefy's backup landing 65 GB on 2026-12-28) stops counting once the line is flat; the `/tmp/claude-<uid>` bind mount of the root disk is left out (same disk, was a second alert) | warning |
| `HostFilesystemReadOnly` | a disk is mounted read-only for 2 min | critical |
| `HostInodesLow` / `…Critical` | < 10% inodes free for 30 min / < 5% for 5 min | warning / critical |
| `HostMemoryLow` / `…Critical` | MemAvailable < 10% for 10 min / < 5% for 5 min | warning / critical |
| `HostSwapHigh` | > 80% of swap used for 15 min | warning |
| `HostCpuHot` / `HostCpuThrottling` | CPU > 75 °C for 10 min / > 80 °C for 5 min | warning / critical |
| `HostNvmeHot` | NVMe at or over its own warning temperature for 10 min | warning |
| `HostLoadHigh` | load15 > 2 per core for 30 min | warning |
| `HostOomKill` | kernel OOM kill in the last 15 min | warning |
| `CustomizationCheckFailing`, `PortUpdaterReattachLoop`, `CustomizationCheckStale` | customization check failed two runs in a row (names the id), `port_updater` reattached >= 2 in 6 h, checker stale > 8 h (`rules/customization-checks.yml`, `_global/scripts/README.md` "customization-check") | warning |
| `RepoDriftPersists`, `RepoDriftCheckStale`, `RepoDriftCollectFailing` | live differs from the repo (`drift_items{host,kind}` > 0 for 24 h), drift check not run for > 36 h (beefy 72 h), a kind cannot be collected for 24 h (`rules/drift.yml`, `_global/scripts/README.md` "repo-drift") | warning |
| `AutoRebootPendingLong` | a required fastpi reboot waits > 21 days: `fastpi-auto-reboot` keeps skipping; names the last skip reason (`rules/auto-reboot.yml`, `Server/12-Auto-Reboot/`) | warning |
| `ClaudeRemoteRestartBlocked` | the 04:00 claude-remote restart deferred > 1 day; names the reason and first blocking command (`rules/claude-remote.yml`, `Server/8-Claude-Scratch/`) | warning |

## Authentik metrics

Job `authentik` scrapes `authentik-server:9300` over the `authentik_authentik_internal` network (Prometheus joins it; the port is not published). Forward-auth latency = `authentik_main_request_duration_seconds{dest="embedded_outpost"}` (summary quantiles, Traefik calls the outpost directly so it is not in Traefik metrics); `dest="core"` is the Django side. Dashboard `fastpi-resources`, row "Authentik workers" (RAM, SSO latency from Traefik, forward-auth latency); baseline `~/notes/docs/claude/reports/archive/2026-11-10/authentik-workers-baseline.md`, 14-day comparison `~/notes/docs/claude/authentik-workers-comparison.md`.

## Activity metrics

Job `activity` scrapes `activity:8080/metrics` every 30 s over the internal `activity_metrics` network (10.24.40.0/29, defined by `../Activity`; Prometheus joins it). Anonymous counts only: `activity_streams{kind,quality,mode}`, `activity_watching_streams`, `activity_downloads{state,kind,quality}`, `activity_listening_sessions`, `activity_audiobook_downloads{state}`, `activity_beefy_up`, `activity_beefy_snapshot_age_seconds`, `activity_viewer_active`, `activity_last_poll_timestamp_seconds`: last-known values, refreshed only while someone views the page (`../Activity/README.md`).

## Prometheus self-monitoring

Job `prometheus` scrapes `localhost:9090`. Rules: `prometheus/rules/prometheus-self.yml`, all warning.

| Alert | Fires when |
|---|---|
| `PrometheusConfigReloadFailed` | last reload failed for 10 min (old config still active) |
| `PrometheusRuleFailures` / `PrometheusMissingRuleEvaluations` | a rule group errors / skips evaluations for 15 min |
| `PrometheusErrorSendingAlerts` / `PrometheusNotificationsDropped` | > 1% send errors / any drop to Alertmanager for 15 min |
| `PrometheusNotConnectedToAlertmanagers` | no Alertmanager discovered for 10 min |
| `PrometheusTSDBCompactionsFailing` / `…ReloadsFailing` | failures in the last 3 h, for 4 h |
| `PrometheusTSDBWALCorruptions` | WAL corruption in the last 3 h |
| `PrometheusNotIngestingSamples` | no samples appended for 10 min |
| `TargetDown` | `up == 0` for 5 min; excludes `blackbox-*` (`BlackboxExporterDown`; sleeping beefy/tower stay `up`), `alertmanager` (`AlertmanagerDown`), `cup` (`CupNotReporting`) |
| `ContainerImageUpdatesAvailable` | `last_over_time(cup_updates_available[20m]) > 0` for 30 min; `notify: weekly`, no message of its own (Monday digest) |
| `CupNotReporting` | `last_over_time(up{job="cup"}[20m]) == 0` for 1 h; Cup is scraped every 15m but a sample is only current for 5m, so a bare selector would never hold for `for:` |

`prometheus.yml`, `blackbox.yml` and `alertmanager.yml` are single-file bind mounts: an editor that replaces the file leaves the container on the old inode, so after editing them run `docker compose up -d --force-recreate <service>` instead of a HUP/reload.

## Endpoint probes

blackbox jobs in `prometheus/prometheus.yml`, rules in `prometheus/rules/public-endpoints.yml`. `blackbox-exporter` resolves `*.holy-grail.ch` through AdGuard to Traefik on the LAN (from a container IP, so outside `local-networks@file`).

| Job | Pass | Targets | Alert |
|---|---|---|---|
| `blackbox-public` | 200/301/302/401/403 | audiobookshelf, sso | `PublicEndpointDown`, `AllPublicEndpointsDown` |
| `blackbox-gated` | 302 to sso.holy-grail.ch | cup, claude-mockups, tracker, avatars, activity (WAN: after its tunnel hostname, `../Activity/README.md`) | `PublicEndpointDown` |
| `blackbox-gated-wake` (15m) | 302 to sso.holy-grail.ch | requests (Seerr, behind `requests-wake`) | `WakeGatedEndpointNotGated` |
| `blackbox-lan-locked` | 403 | radarr, sonarr, prowlarr, bazarr, qbittorrent, sabnzbd, stonks, traefik, adguard | `LanLockedEndpointNotLocked` |
| `blackbox-wan-public` | 200/301/302/401 | audiobookshelf, sso | `PublicPathDown`, `CloudflareTunnelDown` |
| `blackbox-wan-gated` | 302 to sso.holy-grail.ch | cup, claude-mockups, tracker, avatars | `PublicPathDown`, `CloudflareTunnelDown` |
| `blackbox-direct` | ai: 302 to sso with HSTS + CSP, no `cf-ray`; sso: OIDC issuer `sso.holy-grail.ch`, HSTS, no `cf-ray` | ai, sso.holy-grail.ch at the home IP (home DDNS name, targets in the gitignored `prometheus/targets/blackbox-direct.json`, Host/SNI set in the module), no Cloudflare | `DirectPathDown`, `PublicCertExpiringSoon` |

`blackbox-wan-*` run on `blackbox-exporter-wan` (uid 65010, read-only), which resolves through 1.1.1.1/9.9.9.9 and so goes through Cloudflare and the tunnel. Only hostnames with a public DNS record (radarr & co. have none; stonks neither since 2026-12-10, kept that way 2026-12-15: LAN-locked routes stay off public DNS). `CloudflareTunnelDown` = every Cloudflare probe fails while a LAN probe passes; it also fires when fastpi's internet is down.

| Alert | Fires when |
|---|---|
| `CloudflaredTunnelDown` | `cloudflared_tunnel_ha_connections < 1` for 5 min (job `cloudflared`, `cloudflared:20241` over the external network `infra__cloudflare_default`, not published on the host); inhibits `CloudflareTunnelDown` and `PublicPathDown`; a dead scrape is `TargetDown` |

## beefy power

`prometheus/rules/beefy-power.yml`, tests `prometheus/tests/beefy-power_test.yml` + `beefy-power-dst_test.yml`. Probe: `blackbox-beefy` (ssh, never wakes it).

| Alert | Fires when |
|---|---|
| `BeefyWakeLoop` | > 60 up/down changes in 24 h (planned wakes give 7-41), holds 6 h after it drops below; one message per episode |
| `BeefyAwakeLong` | up 6 h since beefy's own boot time (`beefy_boot_time_seconds`, so a Prometheus restart cannot fire it early) with fresh idle metrics (< 15 min) (warning). Not new between 03:58 and 04:45 local; one already firing carries on. No message of its own since 2026-11-25 (INFO, see Alert routing): listed in the 19:00 daily digest with the hours awake per day. Says what keeps it awake from `beefy_idle_busy{reason}` / `beefy_idle_info{detail}`: the idle watcher on beefy writes them, `Server/4-Security-Monitoring/beefy-idle-pull.timer` copies them every 5 min to `beefy_idle.prom` (removed while beefy is down) |
| `TowerAwakeLong` | up 6 h since tower's own boot (`tower_boot_time_seconds`) with a fresh idle-shutdown verdict (< 15 min) (warning, `notify: digest`: 19:00 digest only). Names what keeps it awake from `tower_idle_busy{reason}`: tower's `idle-shutdown` User Script writes `/var/local/tower-idle.prom` every 5 min, `Tower-Waker/scripts/tower-idle-pull.timer` copies it 2.5 min later to `tower_idle.prom` (removed while tower is down) |
| `AiServerAwakeLong` | up 6 h since ai-server's own boot (`ai_boot_time_seconds`) with a fresh idle verdict (< 15 min) (warning, `notify: digest`). Names what keeps it awake from `ai_idle_busy{reason}`: `ai-idle` on ai-server writes `/run/ai-idle.prom` every minute, `AI-Server-Waker/scripts/ai-idle-pull.timer` copies it every 5 min to `ai_idle.prom` (removed while ai-server is down). Rules `prometheus/rules/ai-server-power.yml`, test `prometheus/tests/ai-server-power_test.yml` |

## Jellyfin Popular movies and shows

`prometheus/rules/restore-tests.yml`, test `prometheus/tests/restore-tests_test.yml`. Per-database restore tests: `db_restore_test_ok{host,db,engine}` and `db_restore_test_last_success_timestamp_seconds` from fastpi's weekly `fastpi-restore-test` (`backup-restore-test.prom`) and beefy's weekly `beefy-restore-test` (`beefy_restore_test.prom`, copied by `beefy-idle-pull`, kept while beefy sleeps). No TYPE/HELP in either file (node-exporter rejects a family typed in one textfile, untyped in another). Alerts `DbRestoreTestFailed`, `DbRestoreTestStale` (10 days), `DbRestoreTestMissing`. `Server/5-Backup/README.md`.

`prometheus/rules/jellyfin-popular.yml`, test `prometheus/tests/jellyfin-popular_test.yml`. Source: beefy `Docker/Jellyfin/scripts/popular.py` → `jellyfin-popular.prom` (copied by `beefy-idle-pull`).

| Alert | When |
|---|---|
| `JellyfinPopularFailed` | `jf_popular_last_run_success == 0` for 10 min (run failed or too many title lookups failed; lists of the last good run stay), warning |
| `JellyfinPopularStale` | no run for more than 2 days, for 1 h (after 9 days the request backend refuses everything), warning |
| `JellyfinPopularMdblistNearLimit` | MDBList requests ≥ 90 % of the daily limit (`jf_popular_mdblist_requests` / `jf_popular_mdblist_limit`, suggestion lists; popular.py stops its own lookups at 800), warning, digest only |

## Jellyfin playback watch

`prometheus/rules/jellyfin-playback.yml`, test `prometheus/tests/jellyfin-playback_test.yml`. Source: the beefy `playback-watch` service → `~/.local/state/jellyfin-playback/playback.prom` → `beefy_playback.prom` (copied by `beefy-idle-pull`, kept while beefy sleeps). Also feeds the daily digest section 🎞️ Playback and the morning view (`jellyfin_playback_plays_24h{method}`, `jellyfin_playback_converted_info`).

| Alert | When |
|---|---|
| `JellyfinPlaybackStutter` | last incident (`jellyfin_playback_last_incident_timestamp_seconds`) less than 15 min ago, one alert for all kinds/clients, ends 15 min after the last incident; warning, normal Telegram route; lists recent incidents per kind and client, the active auto-fixes and `ssh beefy playback-watch report --since 1h` |
| `JellyfinPlaybackWatchDown` | no poll for 15 min while beefy is awake (fresh idle metrics), for 10 min, info, `notify: digest` |

## Activity page

No alert rules (removed 2026-11-12): the service polls only while the page is viewed, so its data is stale by design when nobody looks, and a viewer sees the failure on the page. The service down is `TargetDown`.

## Authentik service tokens

`prometheus/rules/authentik-tokens.yml`, test `prometheus/tests/authentik-tokens_test.yml`. Source: `Avatar-Picker/scripts/rotate-secrets.sh token-auto` (timer `avatar-token-rotate`, Tue 22:47) writes `authentik_tokens.prom`; it rotates the token 45 days before expiry.

| Alert | When |
|---|---|
| `AuthentikTokenExpiringSoon` | token expires in < 30 days, for 1 h (rotation did not run or failed), warning |
| `AuthentikTokenRotationFailed` | `authentik_token_rotation_success == 0` for 10 min (old token put back), warning |
| `AuthentikTokenCheckStale` | no check for more than 9 days, for 1 h, warning |

## beefy storage and mover

`prometheus/rules/beefy-storage.yml`, test `prometheus/tests/beefy-storage_test.yml`. beefy writes `storage.prom` (every minute while awake) and `mover.prom` (end of each nightly SSD->HDD mover run); `Server/4-Security-Monitoring/beefy-idle-pull.sh` copies them to `beefy_storage.prom` / `beefy_mover.prom` (kept while beefy sleeps, an invalid fetch keeps the old copy). The mover counters are only written on runs with the SSD tier >= 70 % (absent otherwise); `beefy_disk_smart_raw` comes from `smartctl -n standby`, so series have gaps. `ssd` = both SSDs combined. The daily digest (section 🗄️ Storage) shows SSD/HDD used %, SSD TB written, how often the HDD started and beefy was switched on in the last 24 h and, after a run that moved something, titles, GB and SSD before -> after.

| Alert | Fires when | Severity |
|---|---|---|
| `BeefySsdFilling` | SSD used >= 80 % for 10 min (the mover keeps it <= 70 %; at 80 % mergerfs sends new downloads to the HDD) | warning |
| `BeefyNvmeLow` | beefy NVMe (OS + SABnzbd scratch `/srv/scratch/sabnzbd`) under 250 GB free for 10 min; SABnzbd pauses itself at 150 GB (`beefy_nvme_*` from `indexer-usage.py`) | warning |
| `BeefyHddFilling` | HDD used 80-90 % for 10 min | warning |
| `BeefyHddFull` | HDD used >= 90 % for 10 min (Radarr/Sonarr refuse imports); replaces `BeefyHddFilling` (exclusive expressions) | critical |
| `BeefyMoverFailed` | last run `success == 0` and not a dry run, for 10 min; names the failed titles, points at `journalctl -u beefy-mover` | warning |
| `BeefyMoverNotRun` | last mover run older than 50 h, for 1 h | warning |
| `BeefyMoverVerifyFailures` | `beefy_mover_verify_failures > 0` (a copy read back differed and was discarded), 10 min | warning |
| `BeefyMoverHddOverflow` | `beefy_mover_hdd_overflow_files > 0` (downloads spilled onto the HDD, both SSDs at their mergerfs limit) | warning |
| `BeefyMoverNothingToMove` | real run, SSD used after >= 75 % and 0 titles moved | warning |
| `BeefyHddSpinningUpTooOften` | HDD `Start_Stop_Count` rose by > 30 in 24 h (max - min, tolerates gaps) | warning |
| `BeefyMoverStagingOrphans` / `BeefyMoverDuplicates` | leftovers in `hdd-cold/.tier-staging` / videos on an SSD and the HDD at one path; `notify: digest` | info |
| `BeefySsdWearHigh` | SSD `Wear_Leveling_Count` raw (P/E cycles, QVO rated ~1000) >= 800; `notify: digest` | info |
| `BeefyStorageStale` | `beefy_storage.prom` older than 3 days or missing, for 1 h; `notify: digest` | info |
| `BeefyPullRejected` | `beefy-idle-pull` refuses one of beefy's files (usually a new metric name), for 30 min; `notify: digest` | info |

## SABnzbd paused at night (beefy)

`prometheus/rules/sab-night.yml`, test `prometheus/tests/sab-night_test.yml`. Source: beefy `Movie-Downloads/scripts/night-downloads.py` → `night-downloads.prom` → `beefy-idle-pull.sh` → `beefy_night_downloads.prom` (removed while beefy is down). The script sends its own Telegram at once; this is the backstop (warnings are muted 22:00-07:00, so it shows in the morning).

| Alert | Fires when | Severity |
|---|---|---|
| `SabnzbdPausedAtNight` | SABnzbd paused as a whole in the low tariff (22:00-06:00, Sunday) for more than 15 min | warning |

## Media language (beefy)

`prometheus/rules/media-language.yml`, test `prometheus/tests/media-language_test.yml`. Source: beefy `Movie-Downloads/scripts/language-missing.py` → `security_scan.py media` (04:20 pull) → `media_language_beefy.prom`.

| Alert | Fires when | Severity |
|---|---|---|
| `AudioLanguageNotFound` | a Radarr/Sonarr title tagged `audio-swiss-german` waits 7 days for a Swiss German release (or a grab of it failed later); holds 5 days; `notify: digest`, listed in the daily digest | info |

The textfile stays on fastpi while beefy sleeps, so the series do not go stale; details in `HomeLab-BeefyServer` `Docker/Movie-Downloads/README.md`, "Swiss German not found alert".

## Expiry and disk health

Rules `prometheus/rules/expiry.yml`, `prometheus/rules/disk-health.yml`, tests `prometheus/tests/expiry_test.yml`, `disk-health_test.yml`. The daily digest gets a section **⏰ Act soon** only when something is due: certs ≤ 21 d, domains ≤ 30 d, subscriptions ≤ 30 d (No-IP hostnames ≤ 5 d: their 30-day confirm window would always be listed), firing `Smart*` alerts.

| Job | Runs | Writes | Source |
|---|---|---|---|
| `status-exporter-daily.timer` (pi) | 05:50 Europe/Zurich, `Persistent` | `status_certs.prom`, `status_domains.prom` | TLS handshake with Traefik `127.0.0.1:443` (SNI) for every hostname routed with a `certResolver` in `Traefik/traefik/dynamic`; RDAP for the domains in the due dates source (`/var/lib/due-dates/due-dates.toml`, `DUE_DATES_TOML`); DDNS names resolved and compared with the WAN address (`1.1.1.1/cdn-cgi/trace`) |
| `status-exporter.timer` (pi) | every 5 min, file reads only | `status_subscriptions.prom`, `status_indexers_fastpi.prom` | `/var/lib/due-dates/due-dates.json` (`../Due-Dates`: subscriptions incl. MAM VIP, domains with a date set by hand, No-IP); `/var/lib/abr-bar/usage.json` |
| `smart-exporter.timer` (root) | every 30 min | `smart_fastpi.prom` | `smartctl -n standby -j -a` per disk: a parked disk is skipped, never woken; its last values stay (`smart_standby 1`). Disks named by mountpoint (`/` = `system`) |
| beefy `smart-exporter.timer` / `media-metrics.timer` | 30 / 5 min while awake | `smart_beefy.prom`, `beefy_media.prom` | verbatim copy of `smart_exporter.py`; `Movie-Downloads/scripts/media-metrics.py`; pulled by `beefy-idle-pull.sh`, kept while beefy sleeps |
| beefy `retention.timer` | 30 min while awake | `beefy_retention_leaving.prom` | `Movie-Downloads/scripts/retention.py` (`retention-leaving.prom`: titles leaving within 7 days, for the daily digest); pulled by `beefy-idle-pull.sh`, kept while beefy sleeps |
| beefy idle watcher (`beefy_idle_watcher.py`) | every cycle while awake | `beefy_idle.prom` | adds `beefy_idle_cpu_temp_celsius` (coretemp package) and `beefy_idle_pch_temp_celsius` for the fastpi-resources Temperatures panel; file removed while beefy sleeps, so the series just end (no alert) |

fastpi's two USB disks (`seagate-black` Expansion `0bc2:231a`, `seagate-red` One Touch `0bc2:ab53`) give no SMART: the kernel's `uas` driver blocks ATA pass-through for every Seagate enclosure (`US_FL_NO_ATA_1X`, `uas-detect.h`), so every `-d` type fails and `-n standby` reads them as asleep (2026-11-01). They show `smart_standby 1` and are listed below, so `SmartDiskUnchecked` stays silent for them. Possible fix (owner decision, needs a reboot, the kernel calls these bridges' pass-through broken): append `usb-storage.quirks=0bc2:231a:,0bc2:ab53:` to `/boot/firmware/cmdline.txt`; check after the reboot: `sudo smartctl -d sat -H /dev/sda`.

**No SMART possible** (`homelab:smart_impossible` in `prometheus/rules/disk-health.yml`, keep both in sync; `SmartDiskUnchecked` ignores these, a new or unlisted disk still alerts):

| Host | Disk | Reason |
|---|---|---|
| fastpi | `seagate-black` | Seagate Expansion USB (`0bc2:231a`): `uas` blocks ATA pass-through (every `smartctl -d` type tried 2026-11-02, `-d scsi` gives no values); a `usb-storage` quirk + reboot would fix it: **not done, owner decision 2026-11-02** |
| fastpi | `seagate-red` | Seagate One Touch USB (`0bc2:ab53`): same |

- A TLS handshake runs no Traefik middleware: wake-gated routes (Jellyfin, Seerr, Nextcloud) are checked without waking beefy/tower. Traefik's own `traefik_tls_certs_not_after` lists every cert in the ACME store, including ones no router uses any more; the alerts use only the served certs.
- `.ch` RDAP (rdap.nic.ch) has no end date: `source="anniversary"` = next registration anniversary. holy-grail.ch has its paid end date in the due dates source (`date`, `source="manual"`; GoDaddy, renewed yearly; Cloudflare only does the DNS): a set date warns through `subscription-alerts` (Telegram) and shows with the subscriptions, `DomainExpiringSoon` covers only domains without one. After each renewal update `date`. The domain and No-IP list for these checks is the due dates source (`kind = "domain"` / `"ddns"`, `../Due-Dates`).
- No-IP free hostnames (the home DDNS name, `wg-aemtli.ddns.net`) need a confirm every 30 days (mail ~7 days before; unconfirmed = deleted). `confirmed = <date>` on their `kind = "ddns"` entries in the due dates source gives the end date (+30 days): Telegram via `subscription-alerts` at 5, 3 and 1 days left, on the deadline day (05:37 run, No-IP deletes the hostname that day) and the day after ("deadline passed: re-create the hostname"), dashboard/digest show it as `kind="No-IP hostname"`. After confirming press "Confirmed today" on the [due dates page](https://due-dates.holy-grail.ch/) (or tell Claude "No-IP confirmed"). `DdnsHostnameNotResolving` stays as backstop.
- Subscriptions and other dates (`../Due-Dates`): no rule, `subscription-alerts` sends the Telegram warnings; the dashboard and digest show days left.

| Alert | Fires when | Severity |
|---|---|---|
| `TlsCertExpiringSoon` / `TlsCertExpiryCritical` | served cert ends in 7-21 d / ≤ 7 d, for 1 h | warning / critical |
| `TlsCertNotValid` | served cert does not verify (wrong name, Traefik default cert) | warning |
| `TlsCertProbeFailed` | no handshake for a routed hostname; `notify: digest` | info |
| `DomainExpiringSoon` | registration end (or anniversary) ≤ 30 d | warning |
| `DomainStatusProblem` | RDAP status inactive / hold / redemption / pending delete | warning |
| `DdnsHostnameNotResolving` / `DdnsHostnameWrongAddress` | DDNS name has no address / not the WAN address (`notify: digest`) | warning / info |
| `StatusExporterStale` | certs or domains not run for 2 days, or an RDAP lookup failed; `notify: digest` | info |
| `SmartDiskFailing` / `SmartNvmeCriticalWarning` | SMART overall health FAILED / NVMe critical warning bits | critical |
| `SmartPendingSectors` | pending sectors > 0 | warning |
| `SmartErrorsGrowing` | reallocated, offline-uncorrectable or media errors above their 24 h minimum | warning |
| `SmartWearHigh` | wear indicator ≥ 80 % (NVMe percentage used, SSD normalized wear) | warning |
| `SmartTemperatureHigh` | freshly read (< 1 h) and HDD ≥ 55, SATA SSD ≥ 65, NVMe ≥ 75 °C for 30 min (fastpi NVMe: `HostNvmeHot`) | warning |
| `SmartExporterStale` | fastpi not run for 2 h, beefy for 3 days, or a disk unreadable; `notify: digest` | info |
| `SmartDiskUnchecked` | a parked disk (standby at every run, never woken) with no SMART reading for 14 days: last read older than 14 days, or never read and parked 14 days (`for: 14d`); not for disks under "No SMART possible"; `notify: digest` | warning |

```bash
../_global/install-root-scripts.sh   # smart_exporter.py runs as root from /usr/local/libexec/fastpi
sudo install -m 0644 status-exporter/systemd/status-exporter*.{service,timer} smart-exporter/systemd/smart-exporter.{service,timer} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now status-exporter.timer status-exporter-daily.timer smart-exporter.timer
docker build --target bin --output type=local,dest=status-exporter/bin status-exporter && sudo install -m 0755 status-exporter/bin/status-exporter /usr/local/bin/   # cargo test gates the build
python3 smart-exporter/test_smart_exporter.py
sudo systemctl start status-exporter-daily.service && cat /var/lib/node-exporter/textfile/status_domains.prom
```

## Homelab — morning view

Dashboard `homelab-morning` (`provisioning/dashboards/homelab-morning.json`), rows of stat tiles and small tables that stack to one column on a phone.

| Row | Metrics |
|---|---|
| At a glance | `ALERTS` (critical + warning), `backup_last_success_timestamp_seconds`, `clamav_infected_last_run`, `security_repo_leaks_total` |
| Storage | `beefy_storage_*`, `beefy_mover_*`, `beefy_disk_smart_raw` (HDD start/stop, power cycles per 24 h); trends and categories: dashboard `storage` |
| beefy wake | `beefy_wake_phase{phase}` (state timeline), `beefy_wake_power_cycles_total`, `beefy_wake_failures_total{reason}` (Beefy-Waker textfile `beefy_wake.prom`); dashboard annotations "power-cycle" and "wake failed" on their `changes(…[2m]) > 0` |
| Downloads and requests | `beefy_downloads_night_pending`, `beefy_downloads_queue{state}`, `beefy_downloads_night_imported{,_bytes}{app}` (last 22:00-06:00 window), `beefy_requests{state}` (Seerr `/request/count`), `beefy_request_badges{state}` (request-state.json) |
| Jellyfin popular | `jf_popular_last_run_timestamp_seconds`, `jf_popular_last_run_success` (0/1), `jf_popular_errors`, `jf_popular_items{list}`: written by the beefy popular job to `/home/buntu/.local/state/jellyfin-popular.prom` (the pull copies it only when it has a `jf_popular_last_run_timestamp_seconds ` line) |
| Jellyfin playback | tiles: plays started in 24 h by method (`jellyfin_playback_plays_24h`: direct, repackaged, sound converted, picture converted; n/a when the watch has not polled for 24 h); table "Converted (24 h)" (`jellyfin_playback_converted_info`: user, app, device, title, how, reasons, HDR → SDR, started; newest first); `jellyfin_playback_incidents_total{kind}` (increase per 15 min), `jellyfin_playback_stall_seconds_total{client}`, `jellyfin_playback_active{method}`, `jellyfin_playback_autofix_active{action}` (state timeline) |
| Backups and security | `backup_last_status`, `backup_last_bytes_added`, `security_image_vulnerabilities_fixable` |
| Certificates, domains, subscriptions | `tls_cert_*`, `domain_*`, `ddns_*`, `subscription_expiry_timestamp_seconds` |
| Disk health | `smart_*` per host and disk |
| Indexer usage | `indexer_used`, `indexer_limit` (`host` beefy = Seerr bar, fastpi = audiobook bar) |

## Storage trends

Dashboard `storage` (https://grafana.holy-grail.ch/d/storage, default 90 days; links on top for 30 / 90 / 365 days). Rows: now (used % coloured against the limit, free until the limit, used), forecast (estimate: days until each limit, SSD mover start, growth per month), used vs size with the limit lines per disk, size per category (stacked) with size and titles now, beefy retention.

Disks are never filled to 100 %; each has a limit (`homelab:storage_limit_ratio`, keep in sync with beefy):

| Disk | Limit | Why | Colours |
|---|---|---|---|
| `beefy-ssd` | 80 % | mergerfs `minfreespace` 1479G per SSD: new downloads go to the HDD; the mover starts at 70 % and moves down to 60 % (`/etc/beefy-mover.conf`) | yellow 70 %, orange 75 %, red 80 % |
| `beefy-hdd` | 90 % | mergerfs `minfreespace` 2800G; Radarr/Sonarr refuse imports, SABnzbd pauses and qBittorrent is held below 5758 GiB pool free (= the three reserves, beefy `Movie-Downloads/README.md` "Storage limits") | yellow 80 %, orange 85 %, red 90 % |
| `fastpi-audiobooks` | 80 % | no app stops: red on the audiobook bar from 80 %, `HostFilesystemSpaceLow` at 85 %. Downloads are on seagate-red (SABnzbd `download_free` 500M, qBittorrent none), not this disk | orange 70 %, red 80 % |
| `total` | 100 % of usable | size = each disk's size x its limit, summed | orange 90 %, red 100 % |

| Data | Source | Refresh |
|---|---|---|
| `homelab:storage_{used,size,limit,free_until_limit}_bytes`, `homelab:storage_used_ratio`, `homelab:storage_limit_ratio{disk}` | `prometheus/rules/storage-trends.yml` from `beefy_storage_*` and node_exporter `/mnt/seagate-black` (used = size - free, size = used + avail, the ext4 reserve left out); `total` absent while one disk is missing | every rule cycle |
| `homelab:storage_growth_bytes_per_day`, `homelab:storage_days_until_limit{disk}` | 30-day fit on 1 h steps (subquery, so the raw history counts at once): growth = -deriv(avail); days = where `predict_linear` of free space reaches the limit's reserve, only while filling, 0 once reached. An estimate. `beefy-ssd` has none (the mover holds it at ~70 %, sawtooth): `disk="beefy-pool"` = SSD + HDD together (reserves SSD 80 % + HDD 90 %) carries beefy's forecast | every rule cycle |
| alert `BeefyMoverNotKeepingUp` (warning) | SSD fill at 05:00 UTC (after the mover window 04:00-04:40, longest 05:50 local) above 75 % on 2 nights in a row; replaces `homelab:storage_days_until_mover`. Check `journalctl -u beefy-mover` on beefy, then the inflow | every rule cycle |
| `beefy_library_bytes{kind,quality,tier}`, `beefy_library_titles{kind,quality}`, `beefy_library_files{kind,quality}` | beefy `Movie-Downloads/scripts/media-metrics.py` from the Radarr/Sonarr file records (no disk reads); quality `4k_hdr`, `4k_sdr`, `1080p`, `other`; tier from retention.json; copied by `beefy-idle-pull` into `beefy_media.prom` (kept while beefy sleeps) | hourly while beefy is awake |
| `beefy_retention_bytes{state}`, `beefy_retention_leaving_7d_bytes` | beefy `retention.py` summary via `media-metrics.py`: kept forever vs temporary (freed once deletion runs) | 5 min while awake |
| `fastpi_library_{bytes,items,present}{category}` | `library-exporter/library_exporter.py`: folder sizes of the paths per category in `library-exporter/libraries.toml` (audiobooks, podcasts; ebooks and music have no folder yet: `present 0`, the board shows "no library yet"); item = a folder holding files, CD/Disc folders folded | daily 05:17 (`library-exporter.timer`, `Persistent`) |

The library exporter is Python on purpose (owner 2026-11-16), like the other exporters in this folder; not a Rust candidate.

New library (e.g. ebooks): add its folder to `libraries.toml`, `sudo systemctl start library-exporter.service`. The daily digest line: `🗄️ Storage · SSD 46 % of 80 % · HDD 2 % of 90 % · beefy SSD + HDD together limit in ~N days · audiobooks 22 % of 80 %` ("limit in" only under a year, "at the limit" once reached).

```bash
sudo install -m 0644 library-exporter/systemd/library-exporter.{service,timer} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now library-exporter.timer
python3 library-exporter/test_library_exporter.py
sudo systemctl start library-exporter.service && cat /var/lib/node-exporter/textfile/library_fastpi.prom
```

## Alert routing

`alertmanager/alertmanager.yml` (gitignored; template `alertmanager.yml.example`, same structure). Telegram layout: `alertmanager/templates/telegram.tmpl` (directory mount, edits live after an `amtool`-checked reload). Edit the live file in place (same inode; `sed -i` makes a new one the container does not see: then `docker compose up -d --force-recreate --no-deps alertmanager`), then `docker exec alertmanager amtool check-config /etc/alertmanager/alertmanager.yml && docker exec alertmanager kill -HUP 1`.

| Alerts | Channel | When |
|---|---|---|
| `severity=critical` (edge, DNS, endpoints, disk/RAM critical, rollback failed, secret leak) | `critical`: Telegram + email, with resolved | at once, any time, repeat 12 h |
| `MalwareQuarantined`, `MalwareFound` | Telegram + email, no resolved | at once, any time |
| `DownloadCorrupt` (warning), `DownloadIntegrityErrors`, `DownloadIntegrityMetricsMissing` (info) | Telegram, no resolved | muted 22:00-07:00, text lists title, file, reason (`rules/antivirus.yml`) |
| `ContainerDown` of traefik, cloudflared, crowdsec, adguard*, authentik* | Telegram + email, no resolved | at once, any time |
| Intrusion signs: `SshLoginOutsideLan` (unknown source), `SshLoginUnexpectedUser`, `SecurityFileChanged`, `BeefyBackupSnapshotInFuture`, `SsoLoginNewCountry`, `SsoLoginBlockedTravel` (POSTed by Authentik's worker over network `alertmanager-ingest`, Authentik README "Impossible travel") | Telegram + email, no resolved | at once, any time (never muted) |
| `PlugSwitchedUnexpectedly`, `ServerPowerLost` (POSTed by Home Assistant, `Home-Assistant/config/packages/plug_watch.yaml`) | `telegram-power` (layout `tg.power`), no resolved | at once, any time, one message per event (label `at`) |
| `BeefyWakeFailed` 🆘 (critical), `BeefyWakeRecovered` ✅ (info) (POSTed by Beefy-Waker, `Beefy-Waker/app/recovery.py`); `TowerWakeFailed` 🆘 (critical, label `reason` `no_boot`/`service_down`, once per 6 h), `TowerWakeRecovered` ✅ (info) (POSTed by Tower-Waker, `Tower-Waker/rust/src/alert.rs`, no power-cycle); `AiServerWakeFailed` 🆘 (critical, label `reason` `no_boot`/`service_down`/`model_not_loaded`, once per 6 h), `AiServerWakeRecovered` ✅ (info, also after a plug power-cycle) (POSTed by AI-Server-Waker) | `telegram-power` (layout `tg.power`), no resolved | at once, any time, one message per event (label `at`) |
| `AlertingHeartbeat` | email | every 28 days |
| `DeadMansSwitch` | healthchecks.io webhook (it alerts by Telegram + email) | every 4 min |
| other warnings | Telegram, no resolved | at once, muted 22:00-07:00, once per episode (the digest lists it daily while it lasts) |
| `AlertNotificationsFailing` (email broken) | Telegram, no resolved | at once, muted 22:00-07:00 |
| `BeefyWakeLoop`, `TowerWakeLoop`, `RootkitWarning` | Telegram, no resolved | once per episode, muted 22:00-07:00 |
| label `notify: digest` (69 rules: scanner/collector health, OS updates (`OsUpdatesInstalled`, `OsUpdateWaiting`, `OsRebootPending`, `OsServicesRestartPending`, `OsUpdateReportStale`; `OsUpdateFailed` is a warning), short job-health episodes (`JobHeartbeatStale`, `SystemdUnitFailed`), `JellyfinPopularFailed`, `JellyfinPopularMdblistNearLimit`, host warnings, CrowdSec hygiene, slow posture, VPN/tunnel SSH logins, `NewFixableImageVulnerability`, `AutoUpdateNightly`, `VersionBumpNotRunning` (9 days), `DockerEngineUpdateNotRunning` (2 days), `AudioLanguageNotFound`, `HostRebooted`, expiry/SMART exporter health), the INFO names below, every other `severity: info` | no message (`null`), listed in `DailyDigest` (`homelab:alert_digest_only`) | daily 19:00 |
| label `notify: weekly` (`ContainerImageUpdatesAvailable`, `UnraidUpdateAvailable`, `CriticalImageVulnerabilities`) | no message, figures in `WeeklyUpdateDigest` | Monday 05:00 |
| `DailyDigest`, `WeeklyUpdateDigest` | `telegram-digest` | 19:00 daily, Monday 05:00, never muted |
| `AlertNotificationsFailing{integration="telegram"}` | email | at once |
| any label `test=…` | `telegram-test`, marked 🧪, never email | only when sent on purpose |

- **Quiet hours** (`time_intervals: quiet-hours`, Europe/Zurich, DST-safe): muted sends are dropped; a group still firing at 07:00 is sent then, one that fired and cleared overnight is in the digest.
- **Daily digest** = Telegram "Evening summary – 13 Nov (last 24 h)" at 19:00 (`prometheus/rules/daily-digest.yml`, plain English on purpose; title is the rule summary). Sections: only shown here (`homelab:alert_digest_only`), problems (each also sent, `homelab:alert_sent`), 📨 notes from scripts (`notify.sh digest`, last 24 h, only when there are some, capped at 6), security holes with a fix ready (CVE), automatic updates last night (✅ updated, ❌ failed, ⏳ waiting or held back, 📦 new version waits for you, 🔁 recreated), ⬆️ version bumps and Docker engine (weekly `version_bump_result` of fastpi and beefy from the last 30 h: one line per bump `host project · name from → to`, ✅ applied, ❌ failed or rolled back, ✋ prepared (edge, not automatic, major) with `edit <file line>`, ⏸️ held back or postponed, waiting left out, capped at 8; beefy's `docker_engine_update_result` when not current; 🔑 when a run's Docker Hub login was anonymous or failed; no section otherwise; files via `beefy-idle-pull`, `Server/4-Security-Monitoring/auto-updates.md` "Version bumps"), time switched on (beefy/tower), 🗄️ storage (beefy SSD/HDD and audiobook disk used % of their limit, "limit in ~N days" under a year, SSD TB written, HDD starts and beefy switch-ons, last mover run), 🗑️ leaving the server (beefy retention: temporary titles deleted within the next 7 days, `date · title`, by date then title, capped at 6, from `beefy_retention_leaving_info{key,title,delete_on}`; nothing when none or when the copy is older than 2 days), downloads fixed by themselves (queue-watchdog events; indexer events as "indexer X works again" and "X paused: too many searches"; new burnt-in library hits as one line "Burnt-in: N new (first 3 names) · check on beefy …", kind `burnin_hit`, no line without new hits), 🎞️ playback (plays by method, then the newest conversions: user · app on device · title · picture/sound converted (reasons in plain English via `dg.why`, unknown ones raw, HDR → SDR); no section on a day without plays, "no data from beefy" when the metrics are missing or the watch's last poll is older than 24 h), 📏 transcode limits only on the day beefy measured them (first Sunday of the month: "at once: 4K 3 · audio 16+ · HDR 2 · subtitles 5", "+" = every step fast enough; "partial: <why>" or "not measured: <why>"; `beefy_transcode_limit_*` from `beefy_transcode_limits.prom`, `Docker/Activity/README.md` "Transcode limits"), and only when something is due "Act soon" (see Expiry and disk health). Alert IDs become plain sentences via the `dg.name` template at the top of the description (unknown IDs show as they are: add a line there for a new alert); the subject (host, name) is in brackets, `node-exporter:9100` becomes the host name. Silenced alerts: `🔇 n switched off on purpose: …` (`homelab:alert_silenced`, json-exporter module `alertmanager`). Lists capped (8/6/5/6/6/5/6/4) to stay under 4096 characters.
- **New alert rule:** pick its class in the routing policy below; give it `notify: digest` if it needs no action today (or `severity: info`, which never pages).

### Routing policy (owner 2026-11-22/25: Telegram only for "you must do X")

| Class | Meaning | Where it goes |
|---|---|---|
| ACTION | the owner must do something | Telegram at once (warnings once per episode, muted 22:00-07:00; critical, intrusion, malware, power any time) |
| AUTO-FIX | a safe automatic fix runs, the result is logged | digest (fix done) or ACTION (fix failed) |
| INFO | good to know, nothing to do today | 19:00 daily digest only |
| DROP | nobody needs it | logs / Grafana only |

Audit 2026-11-30 (owner: too many and too long messages). Counts: 7 days to 2026-11-30; alerts = firing episodes (`ALERTS`), Alertmanager sent 69 Telegrams in that week (`alertmanager_notifications_total`, 5-28 a day), the rest from `watchdog-sends.log` and the journals.

| Sender | Message | Per week | Owner must act | Route now |
|---|---|---|---|---|
| Alertmanager | `JobHeartbeatStale` (1-min jobs sampled mid-run, the heartbeat judging itself; fixed in `job_heartbeat.py`) | 263 | no, flap | digest; `JobHeartbeatStaleLong` (> 24 h) Telegram once |
| Alertmanager | `SystemdUnitFailed` | 9 | only when it stays | digest; `SystemdUnitFailedLong` (> 24 h) Telegram once |
| Alertmanager | `JellyfinPopularFailed` | 1 | no, next run retries | digest; `JellyfinPopularStale` stays Telegram |
| Alertmanager | `CustomizationCheckFailing`, `RepoDriftPersists`, `TowerUpButNextcloudDown`, `ContainerCrashLooping`, `BackupRestoreTestFailed`, `RootkitWarning` | 10, 8, 3, 2, 1, 1 | yes | Telegram, once per episode, short layout |
| Alertmanager | critical, intrusion, malware, edge `ContainerDown`, power | 0 | yes | Telegram (+ email), any time, unchanged |
| Alertmanager | `NewFixableImageVulnerability`, `AutoUpdateNightly`, `BeefyAwakeLong`, other digest/info | 328, 13, 5, ≤ 4 | no | digest / weekly, unchanged |
| Alertmanager | `DailyDigest`, `WeeklyUpdateDigest` | 7, 1 | – | the digests |
| queue-watchdog (beefy) | indexers disabled after failures (1337x flapping) | 20 (13 sent, 7 held) | no, the app re-enables it | digest; Telegram once when still disabled after 24 h |
| queue-watchdog (beefy) | download blocked in the queue | 27 (4 sent, 23 held: 22 Bleach episodes for 07:00) | yes | Telegram, one message per app and run (first 3 titles, count, link) |
| queue-watchdog (beefy) | check by hand (guard), removal failed | 0 | yes | Telegram, unchanged |
| `oob-alert.sh` callers fastpi (auto-update/rebuild rollback failed, Authentik lockout/session-ttl apply failed, netns-watch gave up, MAM points cap (`due-dates mam check`), subscription orange/red, restore-test failure, container-exporter fallback) | emergencies | 0 in the journal | yes | Telegram direct, unchanged |
| `oob-alert.sh` callers beefy (abs-key-rotate, Seerr/FlareSolverr rebuild, beefy-backup/restore-test failure) | emergencies | 0 | yes | Telegram direct, unchanged |
| beefy `delete-early.py` | owner copy of a user's early delete | 0 | no | Telegram (unchanged, rare) |
| Radarr, Sonarr, Prowlarr, Seerr, Jellyfin | – | 0 | – | no Telegram connection (Seerr: webhook only, Jellyfin Webhooks plugin: none configured) |
| healthchecks.io, Stonks | dead-man's switch, price alerts | rare | yes | unchanged |

Telegram layout (`tg.message`): what happened (one alert: its summary; several: the first 3 summaries and the count), what to do (description, collapsed), one 🔗 link to the rule in Grafana (`/alerting/list?search=rule:<name>`).
Estimate after the change: ≈ 1-3 immediate messages a day (from 5-28) plus the 19:00 digest.
Scripts: `Docker/_global/scripts/notify.sh action <html>` (Telegram now via `oob-alert.sh`) or `notify.sh digest <source> <text>` (digest note); `oob-alert.sh` stays the independent emergency path.
- **Maintenance:** `Docker/_global/scripts/maintenance-silence.sh on [hours] [reason]` before batch or upgrade work, `off` after: silences ContainerCrashLooping, ContainerDown, ContainerUnhealthy, SecurityFileChanged, HostRebooted, SshLoginOutsideLan; the digest still lists them.
- **Tests:** no separate test chat exists, so 🧪 messages go to the alert group, only when sent on purpose (a POSTed alert with a `test` label, `oob-alert.sh --test`). To check the path without a message: `oob-alert.sh --check`.

```bash
python3 alertmanager/test_routing.py [alertmanager/alertmanager.yml]   # receivers via amtool + quiet-hour muting + digest list same as daily-digest.yml; default: the template
docker exec alertmanager amtool config routes test --config.file=/etc/alertmanager/alertmanager.yml alertname=X severity=warning
```

`AlertmanagerDown` cannot be delivered by the Alertmanager that is down: the cover is the container-exporter Telegram fallback, and for fastpi fully offline the healthchecks.io dead-man's switch.

## Usage per user

Dashboard `usage-per-user` (time range drives the "selected range" tables, "all time" tables ignore it). Collector `usage-collector/usage_collector.py`, nightly at 04:12 Europe/Zurich (`usage-collector.timer`, user `pi`; inside beefy's 03:55 to 04:26 maintenance wake, so Seerr and Jellyfin are reachable without waking it; run `sudo systemctl start usage-collector.service` for an on-demand refresh), writes InfluxDB bucket `usage` (retention infinite).

| Measurement | Source | Tags | Fields |
|---|---|---|---|
| `seerr_request` | Seerr `/api/v1/request` (paginated) | `user`, `media_type` (movie/tv) | `count`, `id` |
| `jellyfin_play` | Jellyfin activity log, start paired with stop | `user`, `kind` (film/episode/unknown) | `plays`, `seconds` |
| `abs_listen` | Audiobookshelf `playbackSessions` | `user` | `sessions`, `seconds` |

- InfluxDB, not Prometheus textfile: points carry their original timestamp, so history backfills and per-day sums work for any range. Re-runs overwrite the same points (idempotent).
- Seerr and Jellyfin: `usage_beefy.py` is piped to beefy over `ssh beefy-direct` and calls both APIs on localhost; the API keys are read on beefy and never copied. beefy asleep (TCP probe of `beefy.homelab:22` fails): skipped, nothing is woken, the next run catches up from the APIs' history. No Playback Reporting plugin is installed, so watch time = stop minus start, capped at the item's runtime; a start without stop counts as a play with 0 s after 6 h.
- `kind`: the Jellyfin item type when the item still exists. Deleted items are classified from the activity log name (`X is playing Title on Device`): `Series - Episode` means episode, plain title means film (heuristic, flagged `guessed`); an unreadable name is `unknown` (shown as "Unknown (deleted)"). Real kinds seen once are remembered in `~/.local/state/usage-collector/kinds.json` and win over a later guess.
- Tables: one row per user, columns Films, Series, (Unknown), Total (requests, watch time), Audiobooks (listening). Ebook and audiobook requests are not tracked yet, so those columns do not exist there.
- Audiobookshelf: read-only SQLite read of `absdatabase.sqlite` (only `username`, never the token column). Sessions of deleted accounts (userId NULL, ABS clears it when a user is deleted) are left out: the name is gone, so they cannot be attributed. No ABS API token exists and creating one needs an admin login; the table is stable, a schema change fails loudly (unit fails).
- Requests deleted in Seerr stay in the history. Users are labelled by name only, no emails.

```bash
sudo cp usage-collector/systemd/usage-collector.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now usage-collector.timer
python3 usage-collector/test_usage.py
sudo systemctl start usage-collector.service && journalctl -u usage-collector -n 5
```

New token: `docker exec influxdb influx auth create -o myorg -d "usage collector write" --write-bucket <usage bucket id>`, file `secrets/usage_influx_token` mode 0400 owner `pi`.

## AI stats

Dashboard `ai-stats` (file `provisioning/dashboards/ai/ai.json`). Counts only: no chat text, no user names (per-user counts: Open WebUI Admin → Analytics, admins only).

| Part | What |
|---|---|
| `ai-stats/` (Rust, user service `ai-stats`) | every 15 s: llama.cpp router `/models` + `/metrics?model=<id>` of each loaded model (key: `~/HomeLab-AI-Server/Docker/Llama-Cpp/secrets/api-keys`), `dcgm-exporter` (`DCGM_FI_DEV_*`), `sensor.ai_power` from InfluxDB (token `secrets/ai_stats_influx_token`, read on `homeassistant` only), Web-VPN `/status` (HomeLab-AI-Server `Docker/Web-VPN`; exit IP compared with the home DDNS name: `HOME_IP_HOST`, else `HOME_DDNS` in `DDNS/.env`) → `ai_stats.prom`. Every series has `scope="ai"`. Host-side pull: the DOCKER-USER guard stays closed to ai-server; only through ai-server's TLS proxy (`:8443` llama, `:9443` dcgm, `:9444` Web-VPN; TLS 1.3, client cert CN=ai-stats from `secrets/ai-tls/`, HomeLab-AI-Server README "Backend TLS"), never wakes it |
| Metrics | `llamacpp_*{model}` (counters reset at each model load: use `rate`/`increase`), `ai_llama_model_loaded{model}`, `DCGM_FI_DEV_*`, `ai_wall_power_watts`, `ai_stats_up` (0 = ai-server off), `ai_stats_updated_timestamp_seconds`, `ai_webvpn_{paused,status_up,tunnel_up,searxng_up,exit_is_home}` (paused = no tunnel key in `~/HomeLab-AI-Server/Docker/Web-VPN/secrets/`), YaCy index `ai_webvpn_yacy_{up,docs,crawl_queue,crawl_paused}` |
| `ai-prom-proxy` | prom-label-proxy: injects `scope="ai"` into every query, only query/series/label APIs. Datasource `prometheus-ai` (uid `prometheus_ai`, `provisioning/datasources/ai.yml`) uses it, so the dashboard can serve an org whose viewers must not read other metrics |
| Alert `AiStatsStale` | no `ai_stats.prom` update for 10 min, 15 min long (info, digest). Rules `prometheus/rules/ai-stats.yml`, test `prometheus/tests/ai-stats_test.yml` |
| Alerts Web-VPN | `AiWebVpnExitIsHome` (critical, 1 min), `AiWebVpnDown` (warning, 15 min, only while ai-server is up and not paused), `AiWebVpnPaused` (info, weekly). Same rules file, test `prometheus/tests/ai-webvpn_test.yml` |
| Alerts ai-health | `ai-health` on ai-server (HomeLab-AI-Server `scripts/health/`, every minute, `/run/ai-health.prom`) is copied with ai-idle's file every 5 min by `AI-Server-Waker/scripts/ai-idle-pull.sh` as `ai_health.prom` (removed while ai-server is off, so nothing fires then). `AiOpenWebuiDown`, `AiWebuiVolumeNotMounted`, `AiBulkNotMounted`, `AiLlamaQueueDown` (warning, 10 min), `AiStrataFallback` (warning at once: llama.cpp stands in for Strata), `AiEccCorrectedErrors` (warning: rasdaemon corrected errors in 24 h > 0), `AiEccUncorrectedOrMce` (critical: uncorrected or MCE in 7 days), `AiHealthStale` (info, digest). Rules `prometheus/rules/ai-health.yml`, test `prometheus/tests/ai-health_test.yml`. Web search down for 15 min is `AiWebVpnDown` |

Who sees it: `homelab-admins` and `homelab-users` (folder Homelab). `ai-users` (org `AI`, only this dashboard): staged, needs the owner (org creation, Authentik binding); Grafana is LAN + VPN only.

```bash
bash ai-stats/install.sh                              # tests, release build, user service
ai-stats --once | head                                # one collection to stdout
systemctl --user status ai-stats
```

## Image updates

| Services | Tier (`_global/auto-update.conf`) | Check |
|---|---|---|
| node-exporter, blackbox-exporter, blackbox-exporter-wan, json-exporter | `auto` (owner 2026-11-11) | `scripts/exporters-scraped.sh`: each exporter scraped by Prometheus since its restart, every such scrape `up` |
| prometheus, alertmanager, grafana, influxdb, telegraf | `notify` (the alert path itself) | by hand; backs up the Grafana + InfluxDB volumes |

## Secrets

Files in `secrets/` (gitignored, mode `0400`, owner = the reading container's uid), mounted via compose `secrets:`, never env values. How-to: `Docker/_global/docs/secrets-as-files.md`.

| File | Owner | Read by |
|---|---|---|
| `grafana_admin_password` | 65050 | `GF_SECURITY_ADMIN_PASSWORD__FILE` (only on first DB create) |
| `grafana_oauth_client_secret` | 65050 | `GF_AUTH_GENERIC_OAUTH_CLIENT_SECRET__FILE` |
| `grafana_influx_token` | 65050 | `provisioning/datasources/influxdb.yml` `$__file{}`. Read-only token `grafana read (+usage …)`: read on buckets `rpi` + `homeassistant` + `usage` (all the dashboards query). A dashboard on a new bucket needs that bucket added to the token |
| `influxdb_admin_password` | 65020 | `DOCKER_INFLUXDB_INIT_PASSWORD_FILE` (only on first setup) |
| `usage_influx_token` | pi | `usage-collector`. Write-only token `usage collector write`: write on bucket `usage` |
| `ai_stats_influx_token` | pi | `ai-stats`. Read-only token `ai-stats read (ai_power)`: read on bucket `homeassistant` |
| `telegraf_influx_token` | 65040 | `telegraf.conf` `@{docker_secretstore:telegraf_influx_token}` |
| `../alertmanager/secrets/*` | 65004 | `alertmanager.yml` `*_file` |
| InfluxDB operator token (`admin's Token`) | 65020, `0600` | not in `secrets/`: the influx CLI config `/etc/influxdb2/influx-configs` in the `influxdb` container (its anonymous volume). Admin work: `docker exec influxdb influx auth list` etc., no `--token` |

`provision-admin-sso.py` writes the OAuth client id into `.env` and the secret into `secrets/grafana_oauth_client_secret` (Authentik README "Re-running the provisioning").
