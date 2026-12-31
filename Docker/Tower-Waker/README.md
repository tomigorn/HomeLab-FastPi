# Tower-Waker

Wakes **tower** (`192.168.1.101`, the Unraid NAS) on demand, so it can power
itself off when idle and come back on first access. Runs on **fastpi**, the
always-on Traefik edge, on host network port **`:9002`** (`:9001` is
[Beefy-Waker](../Beefy-Waker/README.md), which this mirrors — read that README
for the endpoints, the gate, the wake page and the deploy steps; everything
below is only what differs for tower).

Since v2.0.0 the waker is Rust (`rust/`, static binary in a `scratch` image, uid 65006); the old Python app stays in `app/` (`app/Dockerfile.python`) until the owner removes it. Since 2026-11-14 the wait pages count up and `/status` has `waited_seconds` (see Wait pages), so the black-box suite matches only the Rust binary; `run.sh old` fails on those tests.

| Path | What |
|---|---|
| `rust/` | the waker (`src/main.rs` routes + Nextcloud policy + wake failure state, `alert.rs` Alertmanager POST and `tower_wake.prom`, `web.rs` HTTP layer, `wol.rs` magic packet; `web.rs`/`wol.rs` are identical copies of Beefy-Waker's) |
| `tests/blackbox/` | black-box suite (39 tests, fakes for tower, the WoL broadcast and Alertmanager, network-less `ctest.sh` container): `tests/blackbox/run.sh old` (Python) / `run.sh new` (binary from `tower-waker:local`) |
| `scripts/tower-idle-pull.*` | user timer: tower's idle verdict into Prometheus (see Idle verdict) |
| `scripts/tower-maintenance.*` | weekly maintenance wake (service, timer, script), see Weekly maintenance; test: `bash tests/test-maintenance.sh` (31 checks, fake tower and clock) |
| `tests/check_tower_routes.py` | every Traefik router to tower has a wake gate or a deny (post-update check `tower-waker.routes`); test: `python3 tests/test_check_tower_routes.py` |
| `app/` | legacy Python app + `VERSION` (mounted at `/app/VERSION`, shown in the pages) |

## How tower sleeps and wakes (the beefy logic, Unraid flavour)

| Part | beefy | tower |
|---|---|---|
| Idle → power off | systemd watcher, 15 min | User Scripts cron `*/5`, **30 min** idle (`idle-shutdown` on the flash) |
| Busy signals | SSH, VS Code, inbound service conns, CPU/net/disk | SSH/SMB/NFS conns, Nextcloud requests (not probes, not Nextcloud's own crawler) + in-flight uploads, new user files (not `appdata_*`, logs), backup jobs, parity/scrub/SMART jobs, disk writes |
| What keeps it awake, in Prometheus | `beefy-idle-pull` → `beefy_idle_busy{reason}`, `BeefyAwakeLong` | `tower-idle-pull` → `tower_idle_busy{reason}`, `TowerAwakeLong` (digest) |
| Wake fails | plug power-cycle, then `BeefyWakeFailed` | `TowerWakeFailed` only: the 60 s plug cut needs the owner |
| Pause auto-off | `touch /run/beefy-keep-awake` | `touch /boot/config/no-autoshutdown` (survives reboots) |
| WoL armed | netplan `wakeonlan: true` | NIC `Wake-on: g`; the script re-arms it right before `powerdown` |
| Wake on request | `beefy-wake` → `:9001` | `tower-wake` → `:9002`, chained behind a rate limit (Nextcloud is public) |
| Readiness probe | `beefy:22` | `tower:8080` (Nextcloud) — sshd answers ~15 s before the array is up |
| `ssh host` wakes it | yes | yes (`Match host tower` in `~/.ssh/config`) |

30 min, not 15, is deliberate: `disk1` is a WD60EFAX **SMR** drive that
reorganises its shingled zones after writes, and the script gives it a quiet
window before power is cut.

**Unraid gotcha:** User Scripts only installs its cron entries once the array
has started. If the array cannot start (missing/expired licence, bad disk),
the idle-shutdown never runs and tower stays on at full power until someone
powers it off.

## Parity with Beefy-Waker (2026-11-30)

| Beefy-Waker | Tower-Waker | Note |
|---|---|---|
| gate on every beefy route | gate (or deny) on every tower router: only Nextcloud (`cloud.holy-grail.ch`) is routed | `tests/check_tower_routes.py`, post-update check |
| wake page while booting | `waking.html`, `nc.html`, `nc-signin.html` | same |
| Jellyfin cold-start holds (app timeouts 20–30 s, boot ~50 s) | none: boot ~107 s outlasts any hold; sync clients get 503 + `Retry-After: 5` and retry | by design |
| idle watcher + busy metrics + `BeefyAwakeLong` | `idle-shutdown` + `tower_idle_busy` + `TowerAwakeLong` | added 2.1.0; two bugs fixed that kept tower always on (below) |
| keep-awake `/run/beefy-keep-awake` (gone after reboot) | `/boot/config/no-autoshutdown` (survives reboots) | shows as `tower_idle_busy{reason="inhibit"}` |
| night window 03:55–04:45 | none: no nightly tower jobs need it awake; fastpi jobs skip a sleeping tower | |
| failed wake: plug cut + alert | alert only (`TowerWakeFailed`) | owner rule: plug cut needs a yes |
| no-UA / scanner filter | same routers in `nextcloud.yml`; gate wakes only for Nextcloud clients | |

## Wake failure alert (v2.1.0)

| When | What |
|---|---|
| a wake campaign (`WAKE_RETRY_WINDOW`, 300 s) ends and Nextcloud does not answer | `TowerWakeFailed` 🆘 to Alertmanager (route `telegram-power`), label `reason`: `no_boot` (nothing answers: hard power-off, WoL does not work then) or `service_down` (ssh answers, Nextcloud not); once per 6 h |
| tower answers after an alerted failure (next wake, or the 30 s poll while broken) | `TowerWakeRecovered` ✅ |
| always | never switches the plug: recovery = plug off ≥ 60 s, then on (owner) |

Metrics (`/var/lib/node-exporter/textfile/tower_wake.prom`, rewritten on every change): `tower_wake_phase{phase=idle|waking|broken}`, `tower_wake_campaigns_total`, `tower_wake_failures_total{reason}`, `tower_wake_recoveries_total`, `tower_wake_last_event_timestamp_seconds{event=campaign|up|failure|recovery}`. Alert times are UTC (scratch image, no zone data).

```
cat /var/lib/node-exporter/textfile/tower_wake.prom
docker logs tower-waker | grep 'wake failed'
```

## Idle verdict (what keeps tower awake)

| Step | Where |
|---|---|
| `idle-shutdown` (tower, every 5 min) writes `/var/local/tower-idle.prom`: `tower_idle_busy{reason}`, `tower_idle_checks` (of 6), `tower_boot_time_seconds`, `tower_idle_powerdown_timestamp_seconds` | `HomeLab-Unraid-Tower` `boot/config/plugins/user.scripts/scripts/idle-shutdown/script`, test `bin/test_idle_shutdown.sh` |
| `tower-idle-pull.timer` (fastpi user timer, `*:02/5:30`, between the checks so its ssh never counts) copies it to `tower_idle.prom`, removes it while tower is down | `scripts/tower-idle-pull.sh`, test `bash tests/test-idle-pull.sh` |
| `TowerAwakeLong` (6 h up, digest) | `grafana/prometheus/rules/tower-power.yml` |

Reasons: `inhibit`, `ssh`, `smb`, `nfs`, `console`, `data_job`, `nextcloud_requests`, `nextcloud_cron`, `nextcloud_upload`, `resync`, `scrub`, `balance`, `smart_test`, `hdd_writes`, `ssd_writes`, `user_data`.

Fixed 2026-11-30 (tower had not slept since the burn-in ended): blackbox-exporter 0.29 sends `Blackbox-Exporter/…` (the filter wanted `Blackbox Exporter`), and `btrfs subvolume find-new` is inclusive, so the last generation's extents (Nextcloud's app store cache) counted as new user data on every check.

Install the timer: `cp scripts/tower-idle-pull.{service,timer} ~/.config/systemd/user/ && systemctl --user daemon-reload && systemctl --user enable --now tower-idle-pull.timer`

## Cold boot timing (measured 2026-10-14)

Method: `powerdown` over a direct-IP ssh (bypasses the wake hook), 60 s in S5,
one `wakeonlan 60:be:b4:17:0d:e0`, then poll from fastpi. Two runs, ~1 s apart.
Hardware: Celeron N5105 board (`GFJSL-V1.1-R208` BIOS), 16 GB, flash on USB,
1 HDD + 2 SATA SSDs. BIOS at its defaults, no fast-boot tuning done.

| Stage (from the magic packet) | Run 1 | Run 2 | Run 3 |
|---|---|---|---|
| First ping reply | 61.0 s | 62.8 s | 75.3 s |
| ssh port 22 open | 62.9 s | 63.9 s | 76.8 s |
| Unraid webGUI `:80` open | 77.9 s | 79.0 s | 91.3 s |
| Array mounted / Nextcloud `:8080` | — | — | **107.5 s** (run 3, licence restored) |

Run 3 (same method, after the licence was fixed): ping 75.3 s, ssh 76.8 s,
webGUI 91.3 s, Nextcloud 107.5 s — ~13 s slower to ssh than runs 1–2 because
that boot had a ~31 s POST instead of ~17 s (first power-on after a `reboot`
rather than a `powerdown`); kernel→sshd was identical (~46 s).

Breakdown from the kernel's own uptime when ssh opened: **~16.6 s of
firmware/POST** before the kernel, then **~46 s** from kernel to sshd (Unraid
unpacks its whole root filesystem from the USB flash into RAM on every boot,
which is where most of that goes). `powerdown` → machine silent: ~41 s.

So WoL → fully usable (array mounted, Nextcloud answering) is **~105–110 s**,
consistent with the Aug 2026 measurement of ~102 s; `WAKE_COUNTDOWN=120` is
sized right.

Where the time goes and what could change it:
- Firmware 16.6 s is already short (beefy's board takes 27–32 s). Not worth
  BIOS experiments.
- The ~46 s kernel→sshd is Unraid's USB-flash boot (bzroot extraction + plugin
  install). A faster USB stick helps a little; nothing in the BIOS does.
- Array start (+20–25 s) is the HDD spin-up plus pool mount; inherent.

## Wait pages

All pages count **up** from the server's wake start, so a reload, a second tab or the 5-s refresh show the same number. Below it: `Usually ready after about 2 min` (from `WAKE_COUNTDOWN`: under 90 → seconds, else whole minutes) and a bar that fills to 95 % at `WAKE_COUNTDOWN`; after that: full bar + "Taking longer than usual, still trying…".

| Page | Where | Timer |
|---|---|---|
| `waking.html` | 503 from `/gate` (script reload every 5 s, `<noscript>` meta refresh) | rendered by the server; a small script ticks between refreshes; after `WAKE_RETRY_WINDOW` + 60 s in the same tab it shows "Nextcloud did not start" + "Try again" button; hidden when no wake is running (Nextcloud "starting" because tower's ssh answers) |
| `wake.html` | `/`, `/wol` (LAN) | ticks every second, re-syncs to `/status` every 3 s; a running wake opens straight in the waiting view |
| `nc.html` | `/tower-wake/` on cloud | same; gives up after `WAKE_RETRY_WINDOW` + 60 s of server time |
| `nc-signin.html` | Nextcloud asleep, anonymous browser | text only: "It usually takes about 2 min to start after you sign in." |

Wake start: set when a magic packet is sent and no wake is running (a wake with no resend campaign left and older than `WAKE_RETRY_WINDOW` + 60 s counts as over), cleared when Nextcloud (`TARGET_PROBE_PORT`) answers.

```
curl -s http://192.168.1.2:9002/status    # {"up": false, "waited_seconds": 23}; null when no wake is running
```

## Config (`.env`)

Same variables as Beefy-Waker, prefixed `TARGET_*`. The two that differ and
why are commented in `.env.example`: `TARGET_PROBE_PORT=8080` and
`WAKE_COUNTDOWN=120`. `/history` does not work for tower (no journalctl on
Unraid).

## Flash backup (`scripts/tower-flash-backup.sh`)

tower's whole identity lives on its USB flash (`/boot/config`: licence key,
array/pool config, shares, users, secrets, plugins). A systemd **user timer on
fastpi** (`tower-flash-backup.timer`, hourly, units in
`scripts/`, installed to `~/.config/systemd/user/`) runs the script, which copies `/boot/config` to
`~/backups/tower-flash/<date>/` once a day — **only when tower is already
awake** (a direct `ssh true` to the IP with `~/.ssh/tower`, never a WoL; the waker's
`/status` is not used, its probe is Nextcloud), with 30 hard-linked daily
snapshots (real directories) and `latest` pointing at the newest. On success it
writes `tower_flash_backup_last_success_timestamp_seconds` to the node-exporter
textfile dir; alert `TowerFlashBackupStale` fires only when tower has been up for 3 h and the last one is older than 26 h (silent while it sleeps).
Test (offline, fake ssh/rsync): `bash tests/test-flash-backup.sh`. The tree is
mode 700 and outside git (it contains `shadow`, SSH keys, WireGuard keys).
Logs: `journalctl --user -u tower-flash-backup.service`.
Install: `cp scripts/tower-flash-backup.{service,timer} ~/.config/systemd/user/ && systemctl --user daemon-reload && systemctl --user enable --now tower-flash-backup.timer`
Restore: new stick via the USB creator, copy a snapshot onto its `/config`,
boot, Tools → Registration → Replace Key if the GUID changed.

## Weekly maintenance (2026-12-17)

tower sleeps for weeks, and its `backup-local`, the updater and the flash backup only run while it is awake. `tower-maintenance.timer` (fastpi user timer, **Sat 03:20**, no catch-up) runs `scripts/tower-maintenance.sh`. Spec: `docs/specs/tower-weekly-maintenance.md`.

| Step | What |
|---|---|
| Wake | tower asleep: `POST :9002/wake` (`X-Wake: 1`), waits up to 10 min for ssh + `/mnt/disk1` |
| Hold | creates `/boot/config/no-autoshutdown`; only a file it created is removed again (`ExecStopPost --release` too) |
| Jobs | runs the updater and the flash backup, waits for `backup-local` (cron every 30 min on tower) |
| Done | backup-local ok-line of today + dumps + trees, `~/backups/tower-flash/<today>`, updater `done-day` today |
| OS | last, only once both backups are done: `~/HomeLab-Unraid-Tower/bin/tower-os-update.sh --apply` (Unraid patch/minor of the same major, manual zip method, reboot, `bin/tower-verify.sh`); log `~/.local/state/tower-maintenance/os.log` |
| End | all done: inhibit removed, idle-shutdown powers tower off (15 min idle + 30 min HDD settle). Cap 2 h for the jobs (unit limit 3 h with the OS step): gives up, releases, Telegram line |

Metrics `tower_maintenance_*` in `/var/lib/node-exporter/textfile/tower_maintenance.prom` (`last_result` 1/0, `last_success_timestamp_seconds`, `duration_seconds`, `step_ok{step}`). `step_ok{step}` covers wake, backup_local, flash_backup, update, os. Alerts, all critical (Telegram + email): `TowerMaintenanceFailed` (a step not done, for a day after the run), `TowerMaintenanceStale` (no success for 8 days), `TowerMaintenanceNeverRan` (`grafana/prometheus/rules/tower-maintenance.yml`); failed or rolled-back updates: `TowerUpdateFailed`, `TowerOsUpdateFailed` (`rules/tower-updates.yml`).

```
scripts/tower-maintenance.sh --dry-run        # only looks: which jobs are done today, never wakes
systemctl --user start tower-maintenance.service   # run it now (wakes tower if asleep)
journalctl --user -u tower-maintenance.service
cp scripts/tower-maintenance.{service,timer} ~/.config/systemd/user/ && systemctl --user daemon-reload && systemctl --user enable --now tower-maintenance.timer
```

## tower SSD SMART attribute 230 (checked 2026-12-17)

tower's pool SSD `sdd` (WD Red SA500, `WDS200T1R0A`) shows attribute 230 `Media_Wearout_Indicator` at normalized value 001 (raw `4 0 4`), while its own Device Statistics (log 0x07) say `Percentage Used Endurance Indicator` 0 and `Host_Writes_GiB` is 836. That is a WD vendor quirk, not wear.

| Source | Says |
|---|---|
| smartmontools `drivedb.h`, entry "WD Blue / Red / Green SSDs" (lists `WDS200T1R0A`) | names 230 `Media_Wearout_Indicator` with the decode comment "Maybe hex16": the meaning is not documented by WD |
| [smartmontools ticket 1852](https://www.smartmontools.org/ticket/1852) | WD Red SA500 shown as 99 % worn by Proxmox with attribute 230 at 001 |
| [smartmontools ticket 1620](https://www.smartmontools.org/ticket/1620) | WD SSDs with 001 on attribute 230, believed to be a misread entry |

No monitoring uses it: `smart_exporter.py` takes wear only from NVMe `percentage_used` or ATA 177, 231, 233 (`ATA_WEAR`), and only runs on fastpi and beefy (tower has no `smart_*` series). `SmartWearHigh` would read tower's 233 (`NAND_GB_Written_TLC`, value 100) as 0 % worn, so no false alarm, but a future tower exporter must use Device Statistics `Percentage Used` for these drives, never 230 or 233. Unraid's own SMART notifications do not watch 230 (preselected codes in tower's `Preselect.php`: 5, 187, 197, 198, 199; 188 optional); 230 has no threshold (`---`), so smartctl never reports `FAILING_NOW` for it. Not verified: WD's own documentation for 230 (none found).

## Operations

- At most 512 open connections, 10 s to send the request headers; SIGTERM stops it at once.
- Healthcheck: `/tower-waker --health` (GET `/status` on the listen address).
- WoL target (`TARGET_BROADCAST`) must be an IPv4 address (no DNS lookups).
- `POST /wake` and `/nc/wake` need header `X-Wake: 1`, and a browser `Origin` must be this host, else 403 (CSRF guard, same as Beefy-Waker). ssh hook: `Match host tower exec "curl -fsS -m 5 -X POST -H X-Wake:1 http://192.168.1.2:9002/wake"`.
- Out-of-band wake if this container is down: `wakeonlan 60:be:b4:17:0d:e0` on fastpi.
- **Timing/checking trap:** every `ssh tower` fires `/wake`, and because the
  probe is Nextcloud, the waker then resends magic packets every 20 s for 5 min
  whenever Nextcloud is not answering — which re-wakes tower mid-shutdown. To
  reach tower without waking it: `ssh -i ~/.ssh/tower -o IdentitiesOnly=yes root@192.168.1.101`.
  To check whether it is up without waking it: `curl http://192.168.1.2:9002/status`.
- **Scanner traffic must never reach the gate.** 2026-10-16 the TowerWakeLoop alert
  fired: 802 requests/24 h on `cloud.holy-grail.ch`, nearly all internet scanners
  (no User-Agent, `/.env`, `/.git/HEAD`, `wp-login`…), and every new scanner IP woke
  tower. `Traefik/.../nextcloud.yml` now has two higher-priority routers that answer
  403 before the `tower-wake` middleware: one for requests without a User-Agent, one
  for well-known scanner paths (`/remote.php/` exempt: user files may be zips). Any other public host behind a wake gate needs the
  same (or Authentik in front, as Jellyfin has).
- Licence: Unraid refuses to start the array without a valid key on the flash
  (`/boot/config/*.key`); emhttpd logs `cmdStart: no registration key`. Since
  2026-10-14 tower runs a perpetual **Starter** key (`Starter.key`; OS updates
  until 2027-10-14). Keep exactly one `.key` file in `/boot/config/`.

**Rebuild** (`tower-waker:local`, build stage FROM `rust:1-alpine@sha256:…`, pinned by digest, A-30; `cargo test` runs in the build): `flock ~/.cache/claude-work/rust-build.lock ../_global/scripts/update-project.sh . build` (one Rust build at a time on fastpi). Automatic: weekly `rebuild-local` (`Server/4-Security-Monitoring/auto-updates.md` "Local builds") moves the pin, rebuilds, runs the black-box suite on the new image and rolls back on failure; by hand: `python3 ../_global/scripts/rebuild_local.py Tower-Waker`.

**Rollback to Python:** `docker tag tower-waker:pre-rust-2026-11-09 tower-waker:local`, restore `docker-compose.yaml` from git (`git show <commit before the Rust cutover>:Docker/Tower-Waker/docker-compose.yaml`), `docker compose up -d --force-recreate`.
