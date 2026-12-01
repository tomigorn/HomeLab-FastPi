# Tower waker parity with Beefy-Waker

Shutdown and wake of tower work over Traefik like beefy. Details: `Docker/Tower-Waker/README.md`.

## What it does now
- Cause: tower had not slept since the burn-in. Idle check counted the blackbox probe (UA `Blackbox-Exporter/`), an off-by-one in the btrfs `find-new` (last generation counted as new data) and Nextcloud's crawler and appdata as use. Fixed in tower `idle-shutdown` (tower cc49c4d).
- Route guard: every tower router must carry the wake gate (4 routers gated), checked by a test and a post-update check.
- Metrics: idle reasons (`tower-idle.prom` on tower, pulled to `tower_idle.prom` on fastpi by `tower-idle-pull.timer`, 5 min), wake metrics `tower_wake.prom`; waker v2.1.0.
- Alerts: `TowerAwakeLong` digest; `TowerWakeFailed` / `TowerWakeRecovered` Telegram (power channel, never touches the plug).
- No Traefik change.

## Done-list
- ✅ Tests: idle-shutdown 20/0, idle-pull 9/0, route test 4 OK, post-update Tower-Waker 5/0, policy 0 violations
- ✅ Live script equals repo cc49c4d
- ✅ Real path: tower slept 03:20 and 04:00, woke through the public path (mirall UA) in 121-131 s, browser UA gets the sign-in page and no wake
- ✅ Metrics present, counters progress; amtool routes as above
- ✅ No drift in `alertmanager.yml` / `telegram.tmpl`, no Traefik errors in 3 h

## Open
- Desktop sync client keeps tower awake: watch `tower_idle_busy` 1-2 weeks, then decide (see Decisions).
- `TowerWakeFailed` message shows UTC times.
- Wake by `Authorization` header only once the `local-networks` line is removed (later).
- `tower_idle.prom` lags up to one 5-min pull and is missing until the first pull after boot.

## Decisions
- 2026-11-30 owner (backlog): same behaviour as Beefy-Waker.
- 2026-11-30 batch: failure alert never cuts the plug; failure goes to Telegram, long-awake to the digest.

Commits: fastpi 714f1b9 8f08232 b3bb0e0 a0b6f92 2291538, tower cc49c4d.
- 2026-12-01 owner: desktop sync client (checks every 30 s) keeps tower awake: no change yet, watch the `tower_idle_busy` metric for 1-2 weeks first.
- 2026-12-01 owner: no weekly maintenance wake for tower; wake by hand when `TowerFlashBackupStale` fires.
