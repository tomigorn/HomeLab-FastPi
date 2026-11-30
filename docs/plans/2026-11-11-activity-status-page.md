# Activity Status Page Implementation Plan

> **Owner correction 2026-11-11:** pull-when-awake through `activity-gate` replaces the push sidecar; see the spec's last section. Task 1 tests the gate port as excluded; Task 5 builds the gate (nginx config, no Rust sidecar) and the fastpi service gains the Jellyfin/arr parsing from old Task 5 (fixture tests unchanged).

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One SSO-protected page on fastpi showing anonymous counts of who is watching/listening (by content category and playback mode) and what is downloading or waiting, without ever waking beefy or keeping it awake.

**Architecture:** A Rust service `activity` on fastpi keeps the latest snapshot in memory and serves a static page + `/api/state`. the service **pulls** from beefy every 30 s, but only when the Waker `/status` says beefy is up, through a read-only `activity-gate` (nginx) on a beefy port excluded from the idle watcher, which injects the API keys and allow-lists only the needed GET paths. fastpi-local audiobook figures (Audiobookshelf sessions, mouse qBittorrent `abr`) are polled by the service itself. Staleness rule: beefy data counts only if < 90 s old and the Beefy-Waker `/status` says up.

**Tech Stack:** Rust (tokio, hyper 1 http1 server, hyper-util; serde/serde_json; a minimal HTTP client — reuse what other crates in the repo use), scratch images, Docker Compose, Traefik file provider, Prometheus text format.

**Spec:** `/home/pi/Projects/docs/superpowers/specs/2026-11-11-activity-status-page-design.md`

## Global Constraints
- No titles, no user names, no per-user data anywhere (snapshot, logs, metrics, page).
- fastpi never opens a connection to beefy for this feature; beefy only connects outbound to `http://192.168.1.2:<ingest port>/ingest`.
- Snapshot interval 30 s; snapshot trusted only if age < 90 s **and** Waker `/status` `up == true` (`http://192.168.1.2:9001/status`, never wakes).
- Page: `activity.holy-grail.ch`, Traefik `authentik@file`, group `homelab-admins` only; auto-refresh 30 s; phone-friendly; tables + emoji markers.
- `/ingest`: separate Traefik-free LAN path or LAN-only router restricted to 192.168.1.102, header `X-Activity-Token` compared constant-time with a secret file (0400) present on both hosts; body ≤ 64 KiB; JSON schema version field.
- Rust services: `#![forbid(unsafe_code)]`, scratch image, dedicated uid (pick the next free 650xx from `Docker/_global/docs/container-hardening.md` on each host), `read_only`, `cap_drop: [ALL]`, `no-new-privileges`, `mem_limit` ≤ 32m, no published host ports except the LAN ingest if Traefik isn't used for it, `healthcheck` subcommand, digest-pinned base images, `cargo test` in the Docker build.
- Builds on fastpi: `flock /home/pi/.cache/claude-work/rust-build.lock`, `CARGO_BUILD_JOBS=2`, MemAvailable ≥ 1.5 GB. beefy builds on beefy.
- Repo rules both hosts: TDD; commits `Project: …` one line ≤ 15 words; CUSTOMIZATIONS row + post-update check per customization; README per project; checklist row with ❌ (never ✅); smoke test stays green; beefy via `ssh beefy-direct` only, wake only via `curl -s -X POST -H 'X-Wake: 1' http://192.168.1.2:9001/wake`, no keep-awake marker, hold an ssh session while working and end it.

## Category values (exact)
- `kind`: `Movie`, `Episode`, `Anime`, `Audiobook`, `Other`
- `quality`: `4K HDR`, `4K SDR`, `1080p HDR`, `1080p SDR`, `720p`, `SD` (height ≥ 2000 → 4K, ≥ 1000 → 1080p, ≥ 700 → 720p, else SD; HDR = VideoRange/VideoRangeType in {HDR10, HDR10+, DOVI*, HLG})
- `mode`: `direct play`, `direct stream`, `transcode`, `transcode (audio)`
- `state` (downloads): `downloading`, `waiting for night`, `waiting for release`, `importing`, `problem`

## Snapshot JSON (beefy → fastpi), version 1
```json
{"v":1,"at":1794430000,
 "streams":[{"kind":"Episode","quality":"1080p SDR","mode":"direct play","paused":false,"n":1}],
 "downloads":[{"state":"downloading","kind":"Movie","quality":"4K HDR","items":1,"seasons":0,"episodes":0}]}
```

## Review Focus
1. beefy asleep with an old snapshot in memory → page must show "beefy asleep — nobody watching" and downloads "as of HH:MM" (test in Task 2).
2. A forged or oversized `/ingest` (wrong token, > 64 KiB, unknown version, unknown category strings) → 401/413/422, state unchanged (test in Task 2).
3. Jellyfin session without NowPlayingItem / without video stream (music, audiobook in Jellyfin) → counted as `Other`, never crashes the push (test in Task 5).
4. Waker `/status` unreachable → treated as "unknown", page says beefy state unknown, beefy data shown only if < 90 s old (test in Task 2).
5. Audiobookshelf or qBittorrent unreachable/credential missing → audiobook section shows "unavailable", rest of page still works (test in Task 3).

---

### Task 1: beefy idle watcher ignores outbound pushes (verification + guard test)

**Files:**
- Modify (test): beefy `/home/buntu/Projects/Server/8-Idle-Watcher/test_beefy_idle_watcher.py`
- Possibly modify: `Server/8-Idle-Watcher/beefy_idle_watcher.py` (only if the test fails)

**Interfaces:** Produces: guarantee that an established connection from beefy (local ephemeral port) to 192.168.1.2:<ingest port> does not make `count_inbound(...)` / the busy decision true.

- [ ] Step 1: Write `test_outbound_push_to_fastpi_is_not_busy`: feed the existing parser an `ss`/proc-net line set with only an established outbound connection beefy:54321 → 192.168.1.2:9010; assert the conns count is 0 and the reason set has no `conns`.
- [ ] Step 2: Run the watcher tests on beefy; if it passes, the guarantee holds (keep the test). If it fails, change `count_inbound` so only local service ports count, then rerun.
- [ ] Step 3: Commit on beefy: `Server: idle watcher test pins outbound pushes as not busy`.

### Task 2: `activity` service core (fastpi): state, ingest, staleness, API

**Files:**
- Create: `Docker/Activity/rust/Cargo.toml`, `src/main.rs`, `src/state.rs`, `src/ingest.rs`, `src/api.rs`, `src/waker.rs`
- Test: unit tests in each module; `Docker/Activity/tests/blackbox/run.sh` + `test_blackbox.py` (pattern of `Docker/Tower-Waker/tests/blackbox/`)

**Interfaces:**
- Produces: `struct Snapshot { v: u32, at: i64, streams: Vec<Stream>, downloads: Vec<Download> }` (serde, schema above, unknown category strings rejected); `fn view(now: i64, snap: Option<&Snapshot>, waker: WakerState, local: &Local) -> View`; `enum WakerState { Up, Down, Unknown }`; HTTP: `POST /ingest` (204/401/413/422), `GET /api/state` (View as JSON), `GET /health`, `GET /metrics` (`activity_streams{kind,quality,mode} n`, `activity_downloads{state,kind,quality} n`, `activity_beefy_snapshot_age_seconds`).
- `View`: `{beefy: "up"|"asleep"|"unknown", watching: [...], listening: {sessions:n}|null, downloads: [...], downloads_as_of: i64|null, audiobook_downloads: {downloading:n, queued:n}|null}`.

- [ ] Step 1: Tests: `view_fresh_snapshot_and_waker_up_shows_streams`; `view_snapshot_older_than_90s_shows_nobody_watching_and_downloads_as_of`; `view_waker_down_ignores_fresh_snapshot_streams`; `view_waker_unknown_uses_snapshot_only_if_fresh`; `ingest_wrong_token_401_state_unchanged`; `ingest_body_over_64k_413`; `ingest_unknown_kind_422`; `ingest_v2_422`; `metrics_lists_categories_without_titles`.
- [ ] Step 2: Run `cargo test` in the build container (flock); expect failures.
- [ ] Step 3: Implement; token from file path `ACTIVITY_TOKEN_FILE`; persist last snapshot to `/data/last.json` (atomic write) and load it at start; Waker poll every 15 s with 2 s timeout.
- [ ] Step 4: `cargo test` green; black-box suite green against the binary.
- [ ] Step 5: Commit `Activity: Rust service with snapshot ingest, staleness rule and state API`.

### Task 3: fastpi-local audiobook figures

**Files:** Create `Docker/Activity/rust/src/local.rs`; tests in it and in the black-box suite (fakes for ABS and qBittorrent).

**Interfaces:** Produces `struct Local { listening: Option<u32>, abr_downloading: Option<u32>, abr_queued: Option<u32> }`, refreshed every 30 s; `None` = unavailable.
- Sources: Audiobookshelf open sessions endpoint with a read token from an existing secret (find which one the Audiobook-Requests importer/bar uses; mount read-only); mouse qBittorrent `torrents/info?category=abr` through the same read-only path as `Docker/Audiobook-Requests/scripts/abr_bar_usage.py` (Traefik auth-bypass address). Count downloading vs queued states.

- [ ] Step 1: Tests `abs_sessions_counted`, `qbit_abr_downloading_and_queued_counted`, `abs_unreachable_gives_none_rest_ok`.
- [ ] Step 2–4: fail, implement (timeouts 3 s), pass.
- [ ] Step 5: Commit `Activity: audiobook listening and download counts from fastpi services`.

### Task 4: page (static HTML/JS) + deployment on fastpi

**Files:** Create `Docker/Activity/www/index.html` (embedded in the binary via `include_str!` is fine), `Docker/Activity/Dockerfile`, `docker-compose.yaml`, `.env.example`, `.env`, `.gitignore`, `README.md`, `secrets/` (gitignored, token 0400); Traefik `Docker/Traefik/traefik/dynamic/activity.yml`; `Docker/_global/post-update.d/Activity.sh`; rows in `Docker/CUSTOMIZATIONS.md`, `Docker/_global/checklist.md` (❌), `Docker/_global/rebuild-local.conf`, `Docker/_global/auto-update.conf` (notify, local build); Prometheus scrape job for `/metrics` in `Docker/grafana/prometheus/prometheus.yml`.

- Page sections: header (beefy 💤 asleep / 🟢 awake / ❔ unknown, "as of"), **Watching** table (category · mode · count, ⏸ for paused), **Listening** (audiobooks n), **Downloads** table grouped by state (🌙 waiting for night, ⬇ downloading, 📅 waiting for release, 📥 importing, ⚠️ problem → link to `https://requests.holy-grail.ch/requests`), series rows show "N seasons, M episodes remaining". Empty states: "nobody watching", "nothing downloading".
- Ingest path: LAN only — Traefik router on the LAN entrypoint with `local-networks@file` + an IP allow-list middleware for 192.168.1.102, or a published host port bound to 192.168.1.2 only; pick the one consistent with existing LAN-only routes (`beefy-wol`), document it.

- [ ] Step 1: Post-update check first: `activity.page-sso` (public route → 302 to sso), `activity.ingest-guard` (ingest from a non-beefy container → 403/401), `activity.api` (`/api/state` from inside the network → JSON with `beefy` field). Run it: fails (not deployed).
- [ ] Step 2: Build + deploy via `Docker/_global/scripts/update-project.sh Docker/Activity build`; check Traefik log clean.
- [ ] Step 3: Post-update check green; smoke test green; screenshot of the page at phone size for the report (Playwright, deviceScaleFactor 2) reviewed by you.
- [ ] Step 4: Commits: `Activity: page, compose and hardening`, `Traefik: activity route behind SSO and LAN-only ingest`, `grafana: scrape activity metrics`.

### Task 5: beefy `activity-push` sidecar

**Files:** beefy `/home/buntu/Projects/Docker/Activity-Push/` (rust crate, Dockerfile, compose, README, .env/.env.example/.gitignore, secrets token 0400), post-update check, CUSTOMIZATIONS row, rebuild-local row, checklist row, beefy `docker-compose` network access to Jellyfin/Sonarr/Radarr APIs as the existing sidecars do (read-only API keys from existing secret files).

**Interfaces:** Consumes the Snapshot schema (Task 2). Produces a POST every 30 s while beefy is up; no retries storm (one attempt per tick, 3 s timeout).

- Streams: Jellyfin `/Sessions?ActiveWithinSeconds=60` with `NowPlayingItem`; kind from item type + Anime rule (Sonarr `seriesType == "anime"` mapped via the series' path/provider ids, or the Anime library — use the source of truth the split libraries already use; document it); quality from the default video stream; mode from `PlayState.PlayMethod` + `TranscodingInfo` (video vs audio-only); paused from `PlayState.IsPaused`.
- Downloads: Radarr/Sonarr `/queue` (downloading/importing/problem), Seerr `request-state.json` / night-downloads state for `waiting for night` and `waiting for release`; series aggregated per category with seasons and episodes remaining.

- [ ] Step 1: Tests with fixture JSON: `session_4k_hdr_movie_direct_play`, `session_1080p_episode_transcode`, `session_audio_only_transcode`, `session_without_video_is_other`, `anime_series_classified_anime`, `queue_series_aggregates_seasons_and_episodes`, `night_waiting_from_request_state`, `snapshot_has_no_titles_or_users` (serialize and assert no fixture title/user substring appears).
- [ ] Step 2–4: fail, implement, pass; deploy via update-project.sh on beefy (as buntu); verify on fastpi `/api/state` shows `beefy: up` with fresh data; then let beefy sleep and verify the page switches to asleep within 90 s of the Waker reporting down, and that beefy actually goes to sleep (idle watcher log shows no `conns` from the push).
- [ ] Step 5: Commit on beefy `Activity-Push: anonymous playback and download snapshot to fastpi every 30 s`.

### Task 6: docs and wrap-up
- [ ] Wiki for friends? No (admin-only). fastpi `Docker/Activity/README.md` and beefy `Docker/Activity-Push/README.md` describe the data flow, the no-wake guarantee, the staleness rule, categories, token rotation, rollback.
- [ ] Security self-check per both crates (no titles/users in logs, constant-time token compare, limits), offline Trivy scan of both `Cargo.lock` as in previous rewrites.
- [ ] Commit docs; no push.
