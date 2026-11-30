# Activity status page — design (2026-11-11)

## Intent
The owner wants one page that answers "is anybody using the server right now, and what is the server busy with?" without ever waking beefy or keeping it awake. Anonymous and coarse: categories, not titles, not users.

## Goals
- **Watching (Jellyfin, beefy):** number of active streams, grouped by content kind × quality × playback mode, e.g. `Movie · 4K HDR · direct play · 1`, `Episode · 1080p SDR · transcode · 2`. Paused streams shown as paused.
- **Listening (Audiobookshelf, fastpi):** number of active listening sessions (no titles).
- **Downloads and requests:** what is downloading now, what waits for the night window, what waits for release, per category, e.g. `downloading · Movie 4K HDR · 1`, `waiting for night · Anime series 1080p · 2 seasons, 14 episodes`. Audiobook downloads (fastpi mouse/ABR) as `Audiobook · n`.
- **beefy state:** awake / asleep (from Beefy-Waker `/status`, which never wakes), and when beefy is asleep: "nobody watching" plus the last known download queue with its timestamp.
- Very lightweight: one small Rust service on fastpi (owner: "very lightweight, maybe Rust"; homelab rule: self-written code is Rust by default).

## Non-goals
- No titles, no user names, no per-user data, no history or charts (Grafana has history).
- No controls (no "download now", no wake button).

## Anti-goals (failure even if it works)
- The page or anything it triggers wakes beefy or keeps it awake (an inbound connection to beefy counts as busy for its idle watcher; an ssh session counts too).
- A page view causes any request to beefy at all.
- Leaking what someone watches (titles, user names) to anyone.

## Constraints (decided)
- **Data from beefy only via the existing pull path.** beefy's own local loops already poll Jellyfin and the arr apps locally: the Jellyfin playback watcher (`Docker/Jellyfin/playback-watch/` on beefy, writes `beefy_playback.prom`) and the media/download metrics (`beefy_media.prom`, `indexer-bar` / `request-state.json`). They gain anonymous aggregate metrics; fastpi's existing `Server/4-Security-Monitoring/beefy-idle-pull.sh` copies them (it uses `beefy-direct`, never wakes beefy, validates metric names and removes copies when beefy is down). No new connection from fastpi to beefy.
- **The status service on fastpi reads only local sources:** Prometheus' HTTP API (for the pulled beefy metrics and anything already scraped), Beefy-Waker `/status` (local, never wakes), and fastpi-local services (Audiobookshelf sessions, ABR / mouse qBittorrent category `abr`) — read-only, credentials from existing secret files.
- Behind Traefik with `authentik@file` (Holy Grail SSO). **Builder's/owner-default call:** group `homelab-admins` only (it's anonymous, but watching patterns are still private; the owner can widen it later).
- Static HTML + tiny JS, auto-refresh every 30 s, phone-friendly; the page reads one JSON endpoint of the service.
- Hardening like the other Rust services: scratch image, non-root uid, read_only, cap_drop ALL, no-new-privileges, small mem limit (~16–32 MB), no host ports, healthcheck subcommand, `unsafe` forbidden.
- Repo rules: TDD, CUSTOMIZATIONS row + post-update check for the beefy-side metric additions and the new service, docs in sync, wiki/README, project checklist row with ❌ (owner sets ✅).

## Categories (decided)
- **Kind:** Movie, Episode (series), Anime (if the library/type says anime), Music/Other. Audiobook on the fastpi side.
- **Quality:** resolution bucket (4K ≥ 2160, 1080p, 720p, SD) + dynamic range (HDR10/HDR10+/Dolby Vision → "HDR", HLG → "HDR", else SDR).
- **Playback mode:** direct play, direct stream (remux), transcode (video), transcode (audio only).
- **Download states:** downloading now, waiting for night, waiting for release/no release yet, importing, problem (link to Seerr requests page for details).
- **Series downloads:** aggregate per category with counts of seasons and episodes remaining.

## Left to the builder
- Exact metric names and label sets (keep cardinality small: labels are the category values only).
- Which existing beefy loop is the best place for the download aggregates (indexer-bar vs night-downloads vs queue watchdog) — reuse whatever already computes the queue.
- Page layout details; the owner liked compact tables in earlier pages (tables over prose, emoji markers as in the Telegram layout).
- Name and hostname (suggestion: `activity.holy-grail.ch`, project folder `Docker/Activity`).

## Decisions after the builder check (my calls, owner left the how to me)
1. **Freshness: push, not pull.** The existing pull runs every 5 min (`beefy-idle-pull.timer`), too slow for "streams now", and a more frequent ssh from fastpi risks counting as activity on beefy. Instead beefy **pushes**: a small loop on beefy (the playback watcher already polls Jellyfin locally every few seconds) POSTs one anonymous JSON snapshot every 30 s to the status service on fastpi over the LAN (`http://192.168.1.2:<port>/ingest`, shared-secret header from a file on both hosts, LAN-only route, not through Cloudflare). Outbound connections from beefy are not counted by its idle watcher (it counts inbound service-port connections and ssh sessions) — verify that in `beefy_idle_watcher.py` and add a test there that an outbound connection to fastpi is not "busy". No connection from fastpi to beefy at all.
2. **Asleep / stale rule:** the page trusts a snapshot only if it is < 90 s old **and** the Waker `/status` says up. Otherwise: "beefy asleep — nobody watching" (0 streams) and the downloads section shows the last snapshot's download part with "as of <time>". The existing `beefy_playback.prom` / `beefy_media.prom` are not used by the page (they can be stale while beefy sleeps).
3. **Metric names:** no change to existing metrics, dashboards or `beefy-idle-pull.sh` allow-lists; the push is a separate JSON path. The status service also exposes its own small metrics endpoint (streams by category) for Prometheus to scrape locally, so Grafana gets history for free.
4. **Anime:** a Sonarr series with `seriesType == "anime"` on the download side; on the playback side the Jellyfin item belongs to the Anime library/collection the setup uses (check beefy's Jellyfin libraries and the Sonarr root folders; use the same source of truth as the existing split libraries). If an item can't be classified, it is "Episode".
5. **fastpi-local sources:** Audiobookshelf active sessions via its API with an existing read token (find the secret the importer or bar uses), and the mouse qBittorrent category `abr` via the same read-only path `scripts/abr_bar_usage.py` uses (Traefik auth-bypass address). "Audiobook · n" counts downloading and queued (two numbers).
6. **Prometheus not needed for the page:** the service keeps the latest snapshot in memory (and a small state file for the "as of" fallback after its own restart).
7. **Auth:** only Traefik reaches the page (`authentik@file`, group `homelab-admins`); the `/ingest` endpoint is a separate LAN-only router restricted to beefy's address (192.168.1.102) plus the shared secret.

## Owner correction 2026-11-11 (replaces decision 1 "push")
Owner: "it should touch beefy directly but only if it is already awake; then it can ask Jellyfin how many users are streaming what and group it."
- **Pull from fastpi, only when awake:** the `activity` service polls every 30 s, but first asks the Waker `/status` (local, never wakes). Only if `up == true` does it query beefy. A plain TCP/HTTP request cannot wake beefy (WoL is magic-packet only, `Wake-on: g`); the Waker's WoL is never used by this service.
- **Never keeps beefy awake:** queries go to a dedicated read-only gate on beefy (`activity-gate`, nginx-unprivileged, own port, e.g. 8097) whose port is in the idle watcher's `EXCLUDE_PORTS`, so these connections are not counted as activity. The gate allow-lists only the needed GET paths (Jellyfin `/Sessions`, Radarr/Sonarr `/api/v3/queue`, the Seerr `request-state.json` / night-downloads state), injects the API keys itself (keys stay on beefy, fastpi holds none), answers only fastpi (192.168.1.2) per beefy's firewall + nginx `allow`, and strips titles/users? No — stripping happens in the fastpi service; the gate passes JSON through, so the fastpi service must aggregate immediately and never log or store raw responses.
- Grouping/categorisation moves to the fastpi Rust service; beefy gets no Rust sidecar, only the gate config.
- Test that matters: idle watcher test "connection to the activity-gate port is not busy" + a live check that beefy still goes to sleep while the page polls.
