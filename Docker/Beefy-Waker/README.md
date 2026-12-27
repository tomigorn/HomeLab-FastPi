# Beefy-Waker

Wakes **beefy** (`192.168.1.102`) on demand when a request arrives for any
beefy-hosted service, so beefy can sleep (S5 + WoL) to save power and come back
automatically on first access. Runs on **fastpi**, the always-on Traefik edge.

Part of the [beefy migration](https://github.com/tomigorn/HomeLab-BeefyServer)
wake-on-demand phase. The off/on mechanism (`ssh beefy-poweroff` /
`wakeonlan`) already exists; this is the **wake** half. beefy decides when to
*sleep* itself (see `Server/8-Idle-Watcher.md` in the beefy repo).

beefy can be woken **two ways**, both served by one small Rust binary (`rust/`, scratch image, host network, `:9001`; Python original kept in `app/` until the owner removes it):

1. **Automatically** — Traefik's `forwardAuth` gate (`/gate`) fires the WoL when a
   request arrives for a beefy service that's asleep.
2. **Manually** — open the **LAN wake page** (`/`) in a browser to wake beefy on
   demand, with a wait timer and live status.

## 1. Automatic gate (`/gate`)

Traefik cannot run a script as middleware — a middleware is only a built-in, a
Go plugin, or **`forwardAuth`** (Traefik calls an HTTP endpoint and acts on the
status code). So it's a native `forwardAuth` middleware pointing at our gate:

```
request → Traefik router (a beefy host)
            → forwardAuth: GET http://192.168.1.2:9001/gate
                 ├─ beefy reachable?  TCP-probe 192.168.1.102:22
                 │     yes → 200  → Traefik proxies straight to beefy
                 │     no  → send WoL magic packet to 192.168.1.255:9,
                 │           return 503 + auto-refresh "waking up" page
                 └─ browser re-polls every 5s until a poll returns 200
```

- **No third-party WoL package.** The magic packet is a few lines of plain UDP
  `socket`. The only reason a service exists at all is that `forwardAuth` speaks
  HTTP, not shell.
- **No Traefik restart.** Pure dynamic config (`dynamic/beefy-wake.yml`),
  hot-reloaded.

## Jellyfin: sign in to wake (v1.2.0)

Jellyfin's public route cannot sit behind Authentik (native apps can't log in
there), so internet scanners were booting beefy ~3x/day through it. The gate now
takes `?policy=jellyfin` and decides like this:

| beefy state / request | Result |
|---|---|
| Jellyfin healthy (`/health` = `Healthy`, cached 5 s) | pass (200) |
| not healthy, and a wake campaign is running or sshd already answers | "starting" page, no new wake |
| not healthy, browser navigation (`Accept` contains `text/html`) | "asleep, sign in to start" page, **no wake** |
| not healthy, anything else | wake as before |

The sign-in button leads to the public page
`https://jellyfin.holy-grail.ch/beefy-wake/` -> Traefik router `jellyfin-wake-page`
-> Authentik app `jellyfin-wake` (group `streaming-users`) -> rewritten to `/jf/`.
Only `/jf/*` (page, `/jf/status`, `POST /jf/wake`) is reachable that way; no
`/history`, no admin page. The page wakes beefy, counts down, polls Jellyfin's
`/health` (`JELLYFIN_PORT`, 8096) and redirects to `/web/`.

**Readiness (v1.2.1):** "up" for Jellyfin means its `/health` answers `Healthy`,
not merely that port 8096 is open: measured 2026-10-13, the port opens ~5 s before
Jellyfin can serve (200 with a non-API page, then its own 503). A healthy answer is
reused for 5 s because the gate runs for every request of a video stream; unhealthy
answers are never cached. Side effect: if Jellyfin ever turns unhealthy while beefy
is up, its clients get the "starting" page (no wake is sent, sshd answers).

**Cold start (v1.3.0):** `GET /jf/public-info` (Traefik routes Jellyfin's
`/System/Info/Public` here) relays and caches the server identity. While beefy
sleeps, app requests (never browsers) are held up to 18 s (`HOLD_SECONDS`, max 25;
jellyfin-web times out at 20 s, the Android TV app and Traefik's forwardAuth at
30 s), counted from request arrival; then `/jf/public-info` serves the cached
answer (or 503 without a cache) to native apps only (`Authorization: MediaBrowser`); jellyfin-web's connect check has no such header and it logs the user out if its next authenticated call fails after a fake success, so it gets the waking page instead. A cold boot takes ~50 s, so the idea is staged
holds: each request is held just under its timeout and the app's chain of
retries spans the boot. The identity cache lives in memory and in
`/tmp/public-info.json` (`PUBLIC_INFO_CACHE`): it survives a `docker restart`, not a
container recreate (then the first request after a cold start has no cache until
Jellyfin has been up once). Hold slots are limited (`HOLD_SLOTS`, 16): internet
scanners can occupy them while beefy sleeps, and apps then get the pre-1.3.0
instant 503 until a slot frees.
`observe` lines gain `held` (seconds held), `cached` and `sec_fetch_dest`.

**Stream auth (v1.5.0, B-03):** Jellyfin serves `/Videos/<id>/stream?static=true` without a token. Traefik router `jellyfin-stream` (stream/HLS paths) runs the wake gate, then `GET /stream-auth`:

| Request | Answer |
|---|---|
| token in `Authorization` / `X-Emby-Authorization` (`Token="…"`), `X-Emby-Token`, `X-MediaBrowser-Token`, or `api_key`/`ApiKey` in the URL, Jellyfin `/System/Info` accepts it | 200 (cached 60 s as a hash, max 512) |
| no or malformed token, or Jellyfin refuses it | 401 |
| Jellyfin not answering | 503 |
| CORS preflight (`X-Forwarded-Method: OPTIONS`) | 200 |

Tokens are never logged. Rollback: remove router `jellyfin-stream` from `Traefik/traefik/dynamic/jellyfin.yml`.

**`observe` log:** one redacted JSON line per Jellyfin request while beefy is down,
plus `/System/Info/Public` while up; never tokens or query values. Read it with:

```bash
sudo grep -a '"observe ' "$(docker inspect -f '{{.LogPath}}' beefy-waker)" | tail
```

Plain `docker logs` stops early because the log file contains NUL bytes from the
2026-09-01 power cut. Purpose: after 1-2 weeks, decide a safe app (native client)
rule (jellyfin-web clients send their first connect check without the Jellyfin header).

Design: `docs/superpowers/specs/2026-10-11-jellyfin-signin-wake-design.md`.

## Jellyfin: background requests (v2.1.0)

Found 2026-11-12 in the observe log: an Android TV with "Moonfin for Android TV" woke beefy about every 61 min, day and night, with a lone `GET /UserItems/Resume` (Android TV home-screen row refresh); each wake kept beefy up ~16 min. While beefy is down, every non-browser Jellyfin request is now classified per client (the `DeviceId` from the Jellyfin header, else client IP + client name):

| Request | Class |
|---|---|
| `GET` of `/UserItems/Resume`, `/Shows/NextUp`, `/Items/Latest`, `/Users/<id>/Items/Latest`, `/Users/<id>/Items/Resume` | background |
| `GET` of `/socket`, `/Items/<id>/Images/…`, `/Moonfin/Settings/Stream` (v2.5.0: an open app left alone) | background; never starts the follow-up window below |
| ... but the same client sent a foreground request in the last 60 s (`BACKGROUND_FOREGROUND_SECONDS`) | foreground |
| `GET /Users/<id>/Items` with `Limit`, no `ParentId`, within 20 s (`BACKGROUND_FOLLOWUP_SECONDS`, default 10; 20 here because the TV sends it 16–17 s later) after a background request of the same client was skipped (enforce) or would be (observe) (v2.2.0: Moonfin's library list right after its home rows) | background, logged `"followup": true`; it does not count as foreground and does not restart the 10 s |
| anything else (`/System/Info/Public`, `/Users/<id>`, `/UserViews`, `/Users/<id>/Items`, `/Items/<id>`, playback, ...) | foreground |

v2.3.0: several different background paths in a row stay background. Up to v2.2.0 a second one within 2 s counted as an app start and woke beefy; that is exactly the TV's hourly refresh (Resume, NextUp, then `/Users/<id>/Items/Latest` right after a NextUp), which still woke beefy 37 times between 25. and 30.11. A real app start sends `/UserViews`, `/Users/Me` and the like, which wake.

v2.5.0: Moonfin left open on a Samsung TV woke beefy 7 times on 2026-12-22, always on a 50-minute grid, with only a websocket reconnect, artwork or the settings stream. In 6 days of its traffic every real use also sent other requests, which still wake. Not covered: the same TV now and then sends a lone `POST /Sessions/Capabilities/Full` or `/UserViews`; a real app start sends those too.

`BACKGROUND_SKIP` decides what a background request does when it would start a wake:

| Mode | Effect |
|---|---|
| `observe` (default; unknown values fall back to it) | wakes as before, logs `"would": "skip-background"`, counts `beefy_wake_background_total{mode="observe"}` |
| `enforce` | no wake, no hold: instant 503 "Jellyfin is asleep" page (the app shows its offline state), decision `background`, counts `{mode="enforce"}` |
| `off` | no classification at all (pre-2.1.0) |

Beefy up, browsers, and requests during a running wake (`starting`) are never changed. Device ids are never logged.

Reading the observe lines (`class` = the classification, on every app line while beefy is down):

```bash
sudo grep -a '"would": "skip-background"' "$(docker inspect -f '{{.LogPath}}' beefy-waker)" | wc -l   # wakes enforce would have saved
sudo grep -a '"observe ' "$(docker inspect -f '{{.LogPath}}' beefy-waker)" | grep -a '"up": false' | grep -a '"decision": "starting"' | grep -a '"class": "foreground"' | tail   # follow-ups that would still wake in enforce
```

Check the follow-ups before switching: a background wake is followed by more requests from the same TV while beefy boots (`starting`); one with `"class": "foreground"` (e.g. `/Users/<id>/Items`) would start the wake anyway in enforce mode.

Switch to enforce: set `BACKGROUND_SKIP=enforce` in `.env`, then `docker compose up -d` (recreate). Back: `observe`, or `off`.

Effect: follow-ups skipped, and beefy power-ons in the last 24 h (each boot is an up and a down of the `blackbox-beefy` probe; 21-27/day before enforce):

```bash
sudo grep -a '"followup": true' "$(docker inspect -f '{{.LogPath}}' beefy-waker)" | wc -l
curl -s 'http://127.0.0.1:9090/api/v1/query' --data-urlencode 'query=changes(probe_success{job="blackbox-beefy"}[24h]) / 2'
```

## Wake recovery (v1.6.2)

A signed-in wake that does not come up gets one hard power-cycle via beefy's plug, then a Telegram alarm. Code: `rust/src/recovery.rs` (Python original `app/recovery.py`). Design: `docs/superpowers/specs/2026-11-02-wake-recovery-design.md`.

| Phase | Starts | Ends |
|---|---|---|
| `waking` | first wake packet | host answers → `idle`; 120 s nothing on `:22` / service port → `power_cycle` (signed-in only) |
| `waking`, host stops answering | host drops after it had answered (shutting down) | wake packets resume, the 120 s clock restarts from the drop |
| `waking`, plug > 10 W at T1 | beefy draws power but answers no port (updates, fsck) | once 120 s more, then the cut (same checks) |
| `power_cycle` | T1, armed | plug off (read back), 15 s, plug on, wake packets every 20 s → `retrying` |
| `retrying` | plug back on | host answers → `idle` + `BeefyWakeRecovered`; 150 s nothing → `broken` |
| `broken` | T2 failed, plug off on purpose, plug unreachable, or host up but service not ready 300 s after start | beefy answers (→ `BeefyWakeRecovered`) or 6 h latch ends |

Verified live 2026-11-03: after the plug cut beefy stays off by itself (BIOS AC BACK not "Always On") but answers wake-on-LAN (sshd ~50 s after the packet), so `retrying` recovers it. Live tests: the host shell cannot reach beefy's app ports (host-output-guard lets only uid 65005 through); the Rust image has no shell, so run a side container as uid 65005 or use `tests/blackbox/` with fakes.

Never a power cut while beefy answers; at most one per 6 h.

**Interrupted power cycle** (stop, recreate or crash inside the 15 s plug-off window): never switches the plug off.

| When | What |
|---|---|
| plug switched off | `WAKE_STATE_FILE` (`/tmp/power-cycle.state`, volume `cache`) holds the cut time; removed when the window ends |
| SIGTERM inside the window | loop stopped, plug on (≤10 s), `BeefyWakeFailed` "power cycle interrupted"; `stop_grace_period: 20s` |
| start, state file < 10 min old, plug off | plug on once, log + `BeefyWakeFailed`; plug already on or file older: left alone; file removed |

**Loop supervisor:** the recovery loop runs as its own task; if it panics or ends: log, `BeefyWakeFailed` "recovery loop … restarted" (once per process), restart after 1, 2, 4 … 60 s (reset after a 60 s run). The state stays, so a cycle in progress continues.

**Who may escalate** (anyone else only sends a plain wake packet):

| Source | Signed in when |
|---|---|
| `/gate?…&signed_in=1` | flag in the Traefik middleware address (11 gates after `authentik@file`), `X-Authentik-Username` set, peer = Traefik (`TRUSTED_PROXY`) |
| `POST /jf/wake` | `X-Authentik-Username` set, peer = Traefik |

The LAN route `beefy-wol.fastpi.homelab` blanks `X-Authentik-*` (`beefy-wol-strip-authentik`).

**Alarms** (POST to Alertmanager, route `telegram-power`, never muted):

| alertname | Severity | When |
|---|---|---|
| `BeefyWakeFailed` 🆘 | critical | `broken` reached, once per episode; also an interrupted power cycle (plug switched back on) and a restarted recovery loop |
| `BeefyWakeRecovered` ✅ | info | up after a power-cycle or after `broken` |

**Metrics:** `/var/lib/node-exporter/textfile/beefy_wake.prom` (rewritten at start and on every change): `beefy_wake_phase{phase}`, `beefy_wake_campaigns_total{signed_in}`, `beefy_wake_power_cycles_total`, `beefy_wake_failures_total{reason}`, `beefy_wake_recoveries_total{after}`, `beefy_wake_last_event_timestamp_seconds{event}`. Grafana: row "beefy wake" + annotations on `homelab-morning`.

**Test:**
```sh
(cd app && python3 -m unittest -q)                     # state machine, arming, pages
curl -s http://192.168.1.2:9001/status                  # phase, seconds_left, reason, waited_seconds
cat /var/lib/node-exporter/textfile/beefy_wake.prom
../_global/scripts/post-update-check.sh Beefy-Waker     # beefy-waker.recovery, beefy-waker.recovery-auth
```

## 2. Manual LAN wake page (`/` and `/wol`)

Open **`https://beefy-wol.fastpi.homelab/`** in a browser:

- **`/`** (root) — shows the **current state** of the media server and a big **Start media server** button; it does
  **not** wake beefy just because you opened it. Asleep → "The media server is asleep" + button;
  up → "The media server is ready". It polls `/status` every 3 s and live-updates.
  Pressing **Wake** fires the packet and switches to the wait timer.
- **`/wol`** — the one-click variant: on load it **immediately** fires the WoL packet,
  shows the wait timer, and polls `/status` until beefy answers.

Both show the collapsed **Wake history** panel (host names only inside it) and the app version in the footer. Friend-facing texts use service terms, no host names or "magic packet". Broken state: "Try again" button on every page. Version text and history panel meet WCAG AA (contrast at least 4.5:1, history summary at least 44 px tall).

**Wait timer** (wake page, `/jf` cold-start page, 503 "Starting the media server..." page):

| Part | Shows |
|------|-------|
| big number `m:ss` | time waited since the current wake began (`waited_seconds` from the server): a reload, a second tab or the 5 s refresh keep counting, no reset |
| line + bar | "Usually ready after about `WAKE_COUNTDOWN` s"; bar fills to 95 %, full + "Taking longer than usual, still trying…" after that |
| power cycle / retry | count keeps going, bar hidden, "About N s to go." from `seconds_left` |
| broken, idle, beefy up | no timer |

The 503 page renders the number server-side (works without JS) and ticks it every second with a tiny inline script. The "Jellyfin is asleep" page says "It usually takes about `WAKE_COUNTDOWN` s".

- Routed by Traefik (`dynamic/beefy-wol.yml`) on **websecure with the default
  self-signed cert** (TLS options `lan-selfsigned`, `dynamic/tls.yml`) — a `.homelab` name can't get a public cert, so
  the browser warns once; fine for a LAN tool. No change to the global 80→443
  redirect.
- **LAN-only:** the hostname is not in the Cloudflare tunnel (so unreachable from
  the internet), and an `ipAllowList` (LAN + bridge ranges) is a second guard.
- **DNS:** add `beefy-wol.fastpi.homelab → 192.168.1.2` to the LAN DNS (router).
  Works immediately without that via `http://fastpi.local:9001/` (mDNS) or
  `http://192.168.1.2:9001/`.

### Endpoints

| Method | Path | Purpose |
|--------|------|---------|
| GET | `/` | State + manual wake page (HTML) — shows beefy's status + a Wake button; does **not** auto-wake |
| GET | `/wol` | Same page, but **auto-fires** WoL on load (wait timer) |
| GET | `/status` | `{"up": …, "phase": …, "seconds_left": …, "reason": …, "waited_seconds": …}` — TCP-probes beefy + wake recovery phase; `waited_seconds` = seconds since the wake began (`null` when none runs or `broken`) |
| POST | `/wake` | Fire the WoL magic packet → `{"sent": …}`. Needs header `X-Wake: 1`; a browser `Origin` must be this host, else 403 (CSRF guard, D-11). Same for `/jf/wake` |
| GET | `/history` | beefy's boot/sleep timeline (JSON) — fetched from its journal |
| GET | `/gate` | forwardAuth gate; `?port=` override (host is hard-wired to beefy) |

### "beefy history" panel

The wake page has a collapsed **"beefy history"** section; opening it lazy-fetches
`/history` and renders a timeline of awake sessions (and the sleeps between them).

`/history` runs a one-shot SSH to beefy using a **read-only forced-command key** —
beefy's `authorized_keys` pins the command to `journalctl --list-boots -o json`, so
the key can do *nothing else* (no pty, no forwarding). beefy's journal is
persistent, so this is real history across reboots. It only loads while beefy is
awake; otherwise the panel shows "history loads once beefy is awake".

**One-time key setup** (run on fastpi; the private key lives in gitignored `secrets/`):
```sh
cd /home/pi/Projects/Docker/Beefy-Waker && mkdir -p secrets
ssh-keygen -t ed25519 -N "" -C beefy-history -f secrets/beefy-history
chmod 600 secrets/beefy-history
ssh-keyscan -t ed25519 192.168.1.102 > secrets/known_hosts
ENTRY="command=\"journalctl --list-boots -o json --no-pager\",no-pty,no-port-forwarding,no-agent-forwarding,no-X11-forwarding $(cat secrets/beefy-history.pub)"
ssh beefy "grep -q beefy-history ~/.ssh/authorized_keys || echo '$ENTRY' >> ~/.ssh/authorized_keys"
```

**Starting the history fresh** (drop old/experimental boots, track only from now on):
set `BEEFY_HISTORY_SINCE` (epoch microseconds) in `.env` to the current boot's start,
then `docker compose up -d`. **Non-destructive** — beefy's journal is untouched; old
boots are just filtered out of the panel.
```sh
curl -s http://127.0.0.1:9001/history | python3 -c \
  "import sys,json;print([x for x in json.load(sys.stdin) if x['index']==0][0]['first_entry'])"
# put that number in .env as BEEFY_HISTORY_SINCE=<value>, then: docker compose up -d
```

## Files

| File | Purpose |
|------|---------|
| `rust/src/main.rs` | Routes: gate, Jellyfin policy + holds, public-info cache, stream auth, status/wake, pages. |
| `rust/src/background.rs` | Background-request classification (`BACKGROUND_SKIP`). |
| `rust/src/recovery.rs` | Wake recovery state machine, myStrom plug, alert POST, textfile writer. |
| `rust/src/history.rs` | `/history` over SSH in-process (russh, host key pinned from `known_hosts`, wrong key = refused). |
| `rust/src/{web,wol,client,pyfmt}.rs` | HTTP server layer and magic packet (identical copies in Tower-Waker), LAN HTTP client, Python-compatible JSON/float output. |
| `tests/blackbox/` | Black-box suite (134 tests, fakes for beefy, Jellyfin, myStrom, Alertmanager, WoL; network-less `ctest.sh` container): `run.sh old` (Python) / `run.sh new` (binary from `beefy-waker:local`, or `IMAGE=`). `bench.py`: latency of read-only endpoints. |
| `app/` | Legacy Python app (`waker.py`, `recovery.py`, unit tests, `Dockerfile.python`) + `VERSION` (mounted at `/app/VERSION`, shown in the footer). |
| `Dockerfile` | Rust build stage (`cargo test` + build, `rust:1-alpine` pinned by digest), final `scratch` image with the static binary and a uid-65005 `/tmp`. |
| `docker-compose.yaml` | Host network, uid 65005, read-only root, volume `cache` at `/tmp` (public-info cache). |
| `.env` | MAC, broadcast, probe, port, countdown, ssh user, history cutoff (no secrets). |
| `secrets/` | Read-only history SSH key + `known_hosts` (gitignored). |
| `Traefik/.../dynamic/beefy-wake.yml` | The `beefy-wake` forwardAuth middleware (auto gate). |
| `Traefik/.../dynamic/beefy-wol.yml` | The LAN-only `beefy-wol.fastpi.homelab` route (manual page). |

## Deploy

```sh
cd /home/pi/Projects/Docker/Beefy-Waker
flock ~/.cache/claude-work/rust-build.lock ../_global/scripts/update-project.sh . build   # one Rust build at a time on fastpi
tests/blackbox/run.sh new                                                                  # black-box suite on the built binary
```

Rollback to Python (image `beefy-waker:pre-rust-2026-11-09`): `docker tag beefy-waker:pre-rust-2026-11-09 beefy-waker:local`, `git show <commit before the Rust cutover>:Docker/Beefy-Waker/docker-compose.yaml > docker-compose.yaml`, `docker compose up -d --force-recreate`.

The `beefy-wake.yml` / `beefy-wol.yml` files in Traefik's dynamic dir are picked
up automatically — no Traefik restart. (`/history` needs the one-time key setup in
the "beefy history" section above; the page works without it, just without the panel.)

## Attach to a route

Add the middleware to any beefy-bound router:

```yaml
http:
  routers:
    audiobookshelf:
      # ...
      middlewares:
        - beefy-wake          # wakes beefy before proxying
        - audiobookshelf-secure-headers
```

For precise per-service readiness (instead of "host up" on port 22), point the
probe at the service port via the forwardAuth query string — define a sibling
middleware whose `address` ends in `/?port=<service-port>`.

## Config (`.env`)

| Var | Meaning |
|-----|---------|
| `WAKER_LISTEN_PORT` | Port the gate listens on (host network). Default `9001`. |
| `BEEFY_MAC` | MAC to wake. |
| `BEEFY_BROADCAST` | LAN subnet broadcast (`192.168.1.255`, not `255.255.255.255` — fastpi has many docker bridges). |
| `BEEFY_PROBE_HOST` / `BEEFY_PROBE_PORT` | TCP probe target for "is beefy up". `22` = booted. |
| `WAKE_COUNTDOWN` | Usual wake time in seconds shown on the wait pages ("Usually ready after about N s", bar target). Default `60`. |
| `BEEFY_SSH_USER` | SSH user for the `/history` boot-list fetch. Default `buntu`. |
| `BEEFY_HISTORY_SINCE` | Hide boots that started before this epoch-µs cutoff (`0` = show all). See "Starting the history fresh" below. |
| `TRUSTED_PROXY` | Traefik's IP; only its requests count as signed in. `172.24.255.3` |
| `BEEFY_PLUG` | beefy's myStrom plug. `http://192.168.1.152` |
| `ALERTMANAGER_URL` | Where wake alarms go. `http://127.0.0.1:9093` |
| `WAKE_METRICS` | Textfile in the container. `/textfile/beefy_wake.prom` |
| `WAKE_STATE_FILE` | Power-cycle state (plug-off window), in the `cache` volume. `/tmp/power-cycle.state` |
| `BACKGROUND_SKIP` | Lone background app requests while beefy sleeps: `observe` (default), `enforce`, `off`. See "Jellyfin: background requests". |
| `BACKGROUND_FOREGROUND_SECONDS` | A foreground request from the same client within this many seconds makes background requests wake. Default `60`. |
| `BACKGROUND_FOLLOWUP_SECONDS` | After a skipped background request, the same client's `/Users/<id>/Items` (`Limit`, no `ParentId`) within this many seconds is background too. Default `10`. |

## Operations & known limitations

See [`docs/2026-06-26-power-management-review.md`](docs/2026-06-26-power-management-review.md)
for the full adversarial review. The essentials:

**Waking beefy**
- Async server (tokio): a burst of parallel requests (Jellyfin home rows) is served at once.
- `BEEFY_BROADCAST` must be an IPv4 address (no DNS lookups). SIGTERM stops the container at once (inside a power cycle's plug-off window it first switches the plug back on).
- Automatic: any request to a beefy service routed through the `beefy-wake` middleware.
- Manual: the wake page (`/wol`, or `/` + Wake button), or `wakeonlan 74:56:3c:96:79:a3`
  from fastpi (out-of-band fallback if this container is down).

**Keeping beefy awake / not sleeping when it shouldn't**
- beefy sleeps after **15 min** with no SSH, no VS Code Remote, no inbound service
  connection, and low CPU/net/disk. A **detached low-resource job** (compute, download, a
  paused `apt`) can read as idle → real poweroff mid-job. Before any unattended work:
  `sudo touch /run/beefy-keep-awake` on beefy (clears on reboot; `sudo rm` to release).
- Conversely, **any persistent connection to a service port** (a keepalive monitor, a
  left-open browser tab, an idle WebSocket) pins beefy awake indefinitely.

**Hardening applied 2026-06-26**
- `:9001` binds to the **LAN IP** (`WAKER_BIND`), so the raw port isn't exposed on docker
  bridges / other interfaces (Traefik still reaches it — verified).
- A **Docker `healthcheck`** (`GET /status`) reports liveness. Note: plain compose does **not**
  auto-restart on unhealthy (only crashes/OOM are) — it's for observability + future
  autoheal/swarm.
- Slow clients: 10 s to send the request headers, at most 512 open connections (since v2.0.0).

**Known gaps still open (see review for detail)**
- When attaching `beefy-wake` to a real beefy route, gate on the **service port**
  (`?port=<n>`), not host:22 — else a cold boot / shutdown can 502 instead of the waking page.
  *(Applies only once a beefy service is actually routed.)*
- The waker is a **single point of failure** for automatic wakes; `wakeonlan` from fastpi is
  the out-of-band fallback. (Healthcheck gives observability but not auto-restart in plain compose.)

**Versions:** Beefy-Waker `v2.4.0` (page footer + `app/VERSION`), idle-watcher `v1.1.0`
(its startup log banner).

## SSH wake: `ssh beefy` auto-wakes the box

`ssh beefy` (and `scp`/`rsync`/`git`) transparently wakes beefy when it's asleep — **no script,
no proxy, nothing to install.** It connects straight to beefy and fires the wake over HTTP.
Works on the LAN and over the WireGuard VPN, on macOS / Linux / Windows alike.

Add this to your client's `~/.ssh/config`:

```sshconfig
# Fire the Wake-on-LAN (via the waker) before connecting, then SSH straight to beefy.
Match host beefy exec "curl -fsSk -X POST -H X-Wake:1 https://beefy-wol.fastpi.homelab/wake"

Host beefy
    HostName beefy.homelab               # beefy's own name -> 192.168.1.102 (nothing hidden)
    User buntu
    IdentityFile ~/.ssh/your-beefy-key   # your key that's in beefy's authorized_keys
    IdentitiesOnly yes
    ConnectTimeout 5
    ConnectionAttempts 30                # keep retrying the connection while beefy boots (~1 min)
```

**How it works:** the `Match exec` fires one `curl` at the wake URL (sends the WoL packet); then
SSH connects to `beefy.homelab` and `ConnectionAttempts` retries (~1/sec) until beefy's sshd
answers (~1 min later). The address is beefy's real name/IP — the only mention of fastpi is the
wake URL.

**Works because:**
- `curl` is built into macOS, Linux, **and Windows 10+**, and the `Match exec` is a single command
  (no shell pipes), so the *same block* works on Windows too.
- On the LAN the client reaches beefy directly. Over **WireGuard**, the tunnel routes the LAN and
  hands clients **AdGuard** (`192.168.1.2`) as DNS, which resolves `beefy.homelab` ->
  `192.168.1.102` and `beefy-wol.fastpi.homelab` -> `192.168.1.2` — verified on LAN and VPN.
- If a client can't resolve the `.homelab` names, use the IP form for the wake:
  `Match host beefy exec "curl -fsS -X POST -H X-Wake:1 http://192.168.1.2:9001/wake"` (and drop the `-k`).
- Without `-H X-Wake:1` the waker answers 403 and nothing wakes (since v1.4.0).

**Behaviour:** an interactive `ssh beefy` keeps beefy awake (the idle-watcher counts it busy); a
one-off `ssh beefy '<cmd>'` wakes, runs, and lets it sleep again ~15 min later. The wake fires on
every connect (a harmless idempotent WoL); use `/gate` instead of `/wake` to only wake when beefy
is actually down.

Verified end-to-end 2026-06-26 — on the LAN and over WireGuard VPN.

## The sleep half (elsewhere)

This project only **wakes** beefy. beefy decides when to **sleep itself** via the
`beefy-idle-watcher` systemd service in the beefy repo
(`Server/8-Idle-Watcher.md`) — it powers off after sustained inactivity, and the
WoL here brings it back.

**Rebuild** (`beefy-waker:local`, build stage FROM `rust:1-alpine@sha256:…`, pinned by digest, A-30; final image `scratch`; `cargo test` runs in the build): set the `FROM` digest to the current one (`docker buildx imagetools inspect rust:1-alpine`, first `Digest:`), then `docker compose up -d --build`. Automatic: weekly `rebuild-local` (`Server/4-Security-Monitoring/auto-updates.md` "Local builds") moves the pin, rebuilds, runs the black-box suite and rolls back on fail

## Nightly maintenance wake

`maintenance-wake/` sends the 03:55 wake. beefy then holds itself awake 03:58-04:45 (`HomeLab-BeefyServer`, `Server/9-Night-Schedule.md`), so the nightly jobs and the fastpi pulls (04:02-04:20, never waking) always find it up.

## Night jobs wake

`night-jobs-wake/` wakes beefy for a night job only when that job has files waiting (`HomeLab-BeefyServer` `Docker/Movie-Downloads/README.md` "Chapters", "PGS subtitles", "Night jobs: files waiting").

| Unit | When | Does |
|---|---|---|
| `beefy-night-jobs-poll.timer` | every 5 min | Waker `/status` up: `ssh beefy-direct cat ~/.local/state/movie-downloads/waiting-files.json` (beefy counts every 15 min) → `/var/lib/beefy-night-jobs/waiting-files.json`, and beefy's air-day list `air-day.json` → `/var/lib/beefy-night-jobs/air-day.json` ("Air-day check" below). Asleep: nothing, cache kept (never wakes) |
| `beefy-chapters-wake.timer` | 01:50 | for the chapters run 01:55-03:55: beefy down and `chapters` > 0 → `beefy-maintenance-wake`. An early run end lets beefy sleep; the 03:55 wake wakes it again |
| `beefy-pgs-wake.timer` | 22:10, **disabled** | for the PGS run 22:15-01:45, same rule with `pgs-subtitles`. A 22:05 night-downloads wake already has beefy up: then nothing. Armed by the owner together with beefy's `pgs-subtitles.timer` |

| Cached count | Wake |
|---|---|
| > 0 | yes |
| 0, counted ≤ 26 h ago (`BNJ_MAX_AGE`) | no, logged "no … files waiting: beefy stays off" |
| no cache, unreadable, job missing (its count failed on beefy), older than 26 h | yes, logged "(fail open)": work is never dropped silently |

beefy is woken at 03:55 every night, so the count is at most ~22 h old at 01:50. A file imported after beefy's last count waits at most one more night.

## Air-day check

New episodes of requested series on their release day (owner 2026-12-27, spec `HomeLab-BeefyServer` `docs/specs/air-day-check.md`, beefy `Docker/Movie-Downloads/README.md` "Air-day check").

| Unit | When | Does |
|---|---|---|
| `beefy-air-day.timer` | 07:00, 09:00 … 23:00 Europe/Zurich | `beefy-night-jobs air-day`: the cached list (copied by the poll) is for today and has `pending` > 0 or a `later` episode whose air time has passed → beefy asleep: `beefy-maintenance-wake`, wait until the Waker sees it up (5 min) → `ssh beefy-direct …/air-day.py search` (rc 255 = sshd not up yet: retried every 20 s, 4 tries; 30 min max); its last JSON line replaces the cache, so the next slot does not wake for what was found |

| Cached list | Wake |
|---|---|
| today, `pending` > 0 | yes |
| today, 0, nothing aired from `later` | no, "nothing to find today" |
| yesterday's list (the night window did not refresh it) | one wake at the 07:00 slot to refresh it, later slots no |
| none, unreadable | no (fail closed: the 04:17 night search stays the fallback) |

At most 9 searches per episode and day (beefy counts them); a release seen but not allowed ends the day for that episode.

```bash
cd ~/Projects/Docker/Beefy-Waker/night-jobs-wake
sudo install -m 0644 beefy-night-jobs-poll.* beefy-chapters-wake.* beefy-pgs-wake.* beefy-air-day.* /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now beefy-night-jobs-poll.timer beefy-chapters-wake.timer beefy-air-day.timer
./beefy-night-jobs air-day --dry-run                 # air-day decision now, never wakes or searches
sudo systemctl enable --now beefy-pgs-wake.timer   # only when arming the PGS run
./beefy-night-jobs wake chapters --dry-run          # decision now, never wakes
python3 test_beefy_night_jobs.py
```

## Night downloads wake

`night-downloads-wake/` wakes beefy at 22:05 only when downloads wait for the low tariff (Seerr "Can wait", `HomeLab-BeefyServer` `Docker/Movie-Downloads/README.md` "Can wait: downloads at night").

| Unit | When | Does |
|---|---|---|
| `beefy-night-downloads-poll.timer` | every 5 min | Waker `/status` up: `ssh beefy-direct cat ~/.local/state/movie-downloads/night-downloads.json` → `/var/lib/beefy-night-downloads/state.json`. Asleep: nothing, cache kept (never wakes) |
| `beefy-night-downloads-wake.timer` | 22:05 | beefy down and cached `pending > 0`: runs `beefy-maintenance-wake` (Waker gate, wakeonlan fallback). beefy's boot run resumes the downloads. Cache older than 24 h (`BND_MAX_AGE`): ignored and logged "cache stale", no wake |

Why a pull: beefy grabs only while awake and stays up ≥ 15 min after, so a 5-min poll always sees the last count before it sleeps; beefy needs no access to fastpi.

```bash
cd ~/Projects/Docker/Beefy-Waker/night-downloads-wake
sudo install -m 0644 beefy-night-downloads-poll.service beefy-night-downloads-poll.timer beefy-night-downloads-wake.service beefy-night-downloads-wake.timer /etc/systemd/system/
sudo systemctl daemon-reload && sudo systemctl enable --now beefy-night-downloads-poll.timer beefy-night-downloads-wake.timer
./beefy-night-downloads wake --dry-run     # decision now, never wakes
python3 test_beefy_night_downloads.py
```
