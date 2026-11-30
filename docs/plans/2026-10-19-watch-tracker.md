# Watch Tracker (Ryot) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Per-user watch history, ratings that outlive Jellyfin's files: Ryot on fastpi behind Holy Grail, fed by Jellyfin webhooks, linked from Jellyfin web item pages. Recommendations: none in Ryot (Pro-only, owner chose Seerr's Similar/Recommended instead); LocalRecs dropped (no clean Jellyfin 12 build).

**Architecture:** `Docker/Ryot` on fastpi (Ryot + Postgres + a tiny `ryot-go` redirect service) behind Traefik `tracker.holy-grail.ch` with `authentik@file` as outer gate and Ryot's own OIDC login (Authentik `tracker-login`). Jellyfin on beefy posts playback events per user to Ryot's integration URL `/_i/<slug>` over the LAN (Traefik router limited to `local-networks@file`, no forward auth). A JavaScript Injector script on Jellyfin web adds "Rate in Tracker" → `/go/tmdb/<movie|show>/<id>`, which `ryot-go` resolves to `/media/item/<met_id>` by a read-only DB lookup.

**Tech Stack:** Ryot `ghcr.io/ignisda/ryot:v10.5.3`, `postgres:18.6-alpine`, Python 3.13 (stdlib + psycopg 3) for `ryot-go`, Python stdlib `unittest` for helpers, Node `node:test` for the injected script, Jellyfin 12.1 plugins: Webhooks (shemanaev), JavaScript Injector (n00bcodr), LocalRecs (crystal-coding-time fork, pending owner answer).

**Spec:** `/home/pi/Projects/docs/superpowers/specs/2026-10-19-watch-tracker-design.md`

## Global Constraints

- Dashboard name "Tracker", section Media, caption "Watch history & ratings"; Jellyfin link text "Rate in Tracker".
- Host fastpi, project `Docker/Ryot`, route `tracker.holy-grail.ch`, `authentik@file` + OIDC via Authentik, config-as-code like `requests-login`.
- Holy Grail is the only login; Ryot accounts created on first login (`USERS_ALLOW_REGISTRATION=true`, `USERS_DISABLE_LOCAL_AUTH=true`).
- Must not wake beefy or spin its HDD. Ryot + Postgres (+ ryot-go) budget ≤ 600 MiB RSS on fastpi, measured; over budget = stop and report (spec: else place on beefy and say so).
- Web link only; no widget in apps/TV. No Trakt. No score drawn into Seerr/Jellyfin.
- Ratings scale: Ryot default.
- Public repos: no secrets, no mail addresses, no real names (Ryot usernames are emails: never in git, logs pasted in docs, or commits). Webhook URLs contain a secret slug: never in git.
- Commits: `Project: short description`, one line, ≤ 15 words. fastpi: `Ryot:`, `Traefik:`, `Authentik:`, `Global:`; beefy: `Jellyfin:`. Never push.
- Checklist `Docker/_global/checklist.md`: new row `| Ryot | ❌ | ❌ | | |  |`, nothing else filled.
- beefy work: `ssh beefy 'sudo touch /run/beefy-keep-awake'` first, `sudo rm -f /run/beefy-keep-awake` last. Never wake tower.
- After every change: `Docker/_global/scripts/smoke-test.sh` green, `docker logs traefik --since 2m` without errors.

## Review Focus

- Episode playback must land on the **show** in Ryot (series TMDB id), not fail. Official webhook plugin sends only the episode's own ids (12.1 episodes carry no Tmdb id) → Ryot error; hence shemanaev Webhooks (nested `Series.ProviderIds`). Pinned by T2 Step 9 (real episode play).
- One member's playback must never land in another member's Ryot: each hook carries `UserId` of exactly one Jellyfin user. Pinned by `test_hook_bound_to_user` / `test_unknown_user_refused` (T2).
- Items without a TMDB id (home videos, unmatched files): no link on the page (T3 `test_no_tmdb_no_link`) and the integration must not auto-pause after 5 failures (T2 Step 8 turns "auto-pause on errors" off, owner doc says so).
- Re-adding a member (new slug after regenerating the URL) replaces their hook, never duplicates it: `test_add_is_idempotent_per_user` (T2).
- Titles with `&`, `#`, `/`, umlauts and garbage ids: encoded fallback URL, 400 for non-numeric id, never a SQL error: `test_fallback_encodes_title`, `test_non_numeric_id_rejected` (T3).

---

## File Structure

fastpi (`/home/pi/Projects`, HomeLab-FastPi):

| File | Responsibility |
|---|---|
| `Docker/Ryot/docker-compose.yaml`, `.env.example`, `.env`, `.gitignore` | Ryot, ryot-db, ryot-go (template layout) |
| `Docker/Ryot/README.md` | what/where, deploy, owner first login, backup/restore, RAM measured, update |
| `Docker/Ryot/go/app.py`, `go/Dockerfile`, `go/test_app.py` | `/go/tmdb/<kind>/<id>` redirect (T3) |
| `Docker/Ryot/scripts/ryot-db-backup.sh` | nightly `pg_dump -Fc` to `~/backups/ryot/`, keep 14 |
| `Docker/Ryot/systemd/ryot-db-backup.service`, `.timer` | user units, installed to `~/.config/systemd/user/` |
| `Docker/Traefik/traefik/dynamic/tracker.yml` | routes: outpost, `/_i/` LAN-only, `/go/` → ryot-go, catch-all → ryot |
| `Docker/Authentik/scripts/provision-tracker-sso.py` | `tracker` (forward auth) + `tracker-login` (OIDC), ENV lines to `Ryot/.env` |
| `Docker/Authentik/scripts/dashboard-look.py`, `fetch-app-icons.sh`, `README.md` | tile, hidden helper, icon `tracker:ryot`, apps table |
| `Docker/_global/scripts/smoke-test.sh` | Tracker checks |
| `Docker/_global/checklist.md`, `README.md` (repo) | row, project list |

beefy (`~/Projects`, HomeLab-BeefyServer):

| File | Responsibility |
|---|---|
| `Docker/Jellyfin/docker-compose.yaml` | `extra_hosts: tracker.holy-grail.ch:192.168.1.2` |
| `Docker/Jellyfin/scripts/jellyfin_api.py` | shared: read `secrets/api-key`, GET/POST against `http://localhost:8096` |
| `Docker/Jellyfin/scripts/tracker-webhook.py`, `test_tracker_webhook.py` | add/replace/remove a member's hook |
| `Docker/Jellyfin/tracker-link/rate-in-tracker.js`, `rate-in-tracker.test.mjs` | the injected link |
| `Docker/Jellyfin/scripts/tracker-link.py`, `test_tracker_link.py` | upsert the script into JavaScript Injector config |
| `Docker/Jellyfin/README.md` | plugins, "Tracker: add a household member", LocalRecs |

---

### Task 1: Ryot on fastpi (compose, Traefik, Authentik OIDC, tile, backup, smoke)

**Files:**
- Create: `Docker/Ryot/{docker-compose.yaml,.env.example,.env,.gitignore,README.md}`, `Docker/Ryot/scripts/ryot-db-backup.sh`, `Docker/Ryot/systemd/ryot-db-backup.{service,timer}`, `Docker/Traefik/traefik/dynamic/tracker.yml`, `Docker/Authentik/scripts/provision-tracker-sso.py`
- Modify: `Docker/Authentik/scripts/dashboard-look.py` (APPS, HIDDEN), `Docker/Authentik/scripts/fetch-app-icons.sh` (ICONS), `Docker/Authentik/README.md` (apps table), `Docker/_global/scripts/smoke-test.sh`, `Docker/_global/checklist.md`

**Interfaces:**
- Produces: containers `ryot` (:8000, networks `ryot_internal` + `traefik_proxy`), `ryot-db` (`ryot_internal` only). `.env` keys used later: `RYOT_DB_PASSWORD`, `RYOT_GO_DB_PASSWORD` (T3). Public URL `https://tracker.holy-grail.ch`; integration URL form `https://tracker.holy-grail.ch/_i/<slug>` reachable only from `local-networks@file`. Traefik router names `tracker-outpost`, `tracker-integrations`, `tracker` (T3 adds `tracker-go`).

- [ ] **Step 1: RAM baseline.** `free -m` and `docker stats --no-stream --format '{{.Name}} {{.MemUsage}}' | sort` → note in scratch. (2026-10-19: 3025 MiB available, 4754 MiB swap used.)

- [ ] **Step 2: Compose project per template.** `docker-compose.yaml` sectioned like `Docker/Authentik/docker-compose.yaml`:
  - `ryot-db`: `postgres:18.6-alpine`, `container_name: ryot-db`, volume `ryot-db:/var/lib/postgresql`, env `POSTGRES_USER=ryot`, `POSTGRES_DB=ryot`, `POSTGRES_PASSWORD=${RYOT_DB_PASSWORD:?}`, healthcheck `pg_isready` as in Authentik, network `ryot_internal`.
  - `ryot`: `ghcr.io/ignisda/ryot:${RYOT_TAG:-v10.5.3}`, `container_name: ryot`, `restart: unless-stopped`, no published ports, `depends_on ryot-db healthy`, healthcheck `curl -fsS http://localhost:8000/health` (curl is in the image), networks `ryot_internal`, `traefik_proxy` (external).
  - Env (in `.env`, passed via `env_file`): `TZ=Europe/Zurich`, `FRONTEND_URL=https://tracker.holy-grail.ch`, `DATABASE_URL=postgres://ryot:${RYOT_DB_PASSWORD}@ryot-db:5432/ryot` (set in `environment:` so the password lives once), `SERVER_ADMIN_ACCESS_TOKEN=` (secret, `openssl rand -hex 32`), `SERVER_OIDC_CLIENT_ID=`, `SERVER_OIDC_CLIENT_SECRET=` (both written by Step 5), `SERVER_OIDC_ISSUER_URL=https://sso.holy-grail.ch/application/o/tracker-login/`, `FRONTEND_OIDC_BUTTON_LABEL=Sign in with Holy Grail`, `USERS_ALLOW_REGISTRATION=true` (needed: OIDC users are only auto-created while on), `USERS_DISABLE_LOCAL_AUTH=true`, `DISABLE_TELEMETRY=true`, `SERVER_GRAPHQL_PLAYGROUND_ENABLED=false`, `MOVIES_AND_SHOWS_TMDB_ACCESS_TOKEN=` (secret; TMDB "API Read Access Token", by hand, see question c3), `SERVER_PRO_KEY=` only if the owner answers c1 with "buy Pro".
  - `ryot` must resolve `sso.holy-grail.ch` to the LAN like Jellyfin does: `extra_hosts: ["sso.holy-grail.ch:192.168.1.2"]` (keeps OIDC discovery off the tunnel). Verify in Step 7 that discovery works; drop it if Traefik's `sso` route is already reachable from the container and the comment explains why.
  - `.gitignore` per sample plus `backups/`. `.env.example` = `.env` with secrets blank, starts `COMPOSE_PROJECT_NAME=ryot`.

- [ ] **Step 3: Traefik route `tracker.yml`** modelled on `requests.yml` (no wake middleware, service `http://ryot:8000`):
  - `tracker-outpost`: `Host(tracker) && PathPrefix(/outpost.goauthentik.io/)`, priority 10, `authentik@file`.
  - `tracker-integrations`: `Host(tracker) && PathPrefix(/_i/)`, priority 20, middlewares `local-networks@file` only (Jellyfin is not a browser; the slug is the credential). Header comment says why.
  - `tracker`: `Host(tracker)`, priority 1, `authentik@file`, `default-rate-limit@file`, `tracker-secure-headers` (copy of requests' headers, `frameDeny: true`).
  - Check: `docker logs traefik --since 2m 2>&1 | grep -i -E 'error|tracker'` → nothing new.

- [ ] **Step 4: Write the smoke checks first (they fail now).** New block `== Tracker (Ryot)` in `smoke-test.sh`:
  - `running ryot ryot-db`
  - `check "ryot version" 'v10\.5\.3' "$(docker inspect -f '{{.Config.Image}}' ryot)"`
  - `check "tracker -> sso" 'sso\.holy-grail\.ch/application/o/authorize/'` (curl via `--resolve tracker.holy-grail.ch:443:192.168.1.2`, like `requests`)
  - `check "tracker OIDC discovery" '^200$' "$(http https://sso.holy-grail.ch/application/o/tracker-login/.well-known/openid-configuration)"`
  - `check "tracker integrations public 403" '^403$' "$(http -X POST https://tracker.holy-grail.ch/_i/smoke)"` (public path via Cloudflare)
  - `check "tracker integrations LAN reach ryot" '^(400|404|422)$'` for the same POST via `--resolve …:192.168.1.2` (accept what Ryot answers for an unknown slug, record the observed code in the comment)
  - `check "ryot backup < 2 days"` on the newest `~/backups/ryot/ryot-*.dump` mtime, pattern as the clamav check.
  - Run `Docker/_global/scripts/smoke-test.sh 2>&1 | grep -A8 Tracker` → FAIL lines.

- [ ] **Step 5: Authentik provisioning `provision-tracker-sso.py`.** Same imports/helpers as `provision-media-sso.py` (`proxy()`, `oidc()`, `app_for()` copied; header comment says it runs locally because the secrets go to fastpi, not beefy). Group `streaming-users`.
  - `app_for("tracker", "Tracker", "https://tracker.holy-grail.ch", "streaming-users")` (forward auth, dashboard tile)
  - `oidc("tracker-login", ["https://tracker.holy-grail.ch/api/auth"])`, `app_for("tracker-login", "Tracker login", …, provider=…)`
  - prints `ENV Ryot/.env SERVER_OIDC_CLIENT_ID=…`, `ENV Ryot/.env SERVER_OIDC_CLIENT_SECRET=…`, `OK provisioned`
  - Run: `cd Docker/Authentik && docker compose exec -T server ak shell < scripts/provision-tracker-sso.py 2>/dev/null | python3 scripts/apply-sso-env.py` → `set …/Ryot/.env SERVER_OIDC_CLIENT_ID`, `… SECRET`, `OK provisioned`. Run twice: second run changes nothing (same client id in `.env`).

- [ ] **Step 6: Dashboard tile.** `dashboard-look.py`: `"tracker": ("Media", "Watch history & ratings", None)` after `requests`; `"tracker-login"` into `HIDDEN`. `fetch-app-icons.sh`: `"tracker:ryot"` (exists at the pinned commit, checked 200). Run `./scripts/fetch-app-icons.sh && docker compose exec -T server ak shell < scripts/dashboard-look.py`. README apps table: rows for `tracker` and `tracker-login` like the Requests rows, plus the run command.

- [ ] **Step 7: Deploy.** `cd Docker/Ryot && docker compose up -d && sleep 60 && docker compose ps` → both healthy. `docker logs ryot 2>&1 | grep -i -E 'error|panic|jemalloc' | head` → nothing (jemalloc page-size crash on Pi 5 is fixed since v10.4, fastpi has 16K pages). `docker exec ryot curl -s localhost:8000/backend/config | grep -o '"oidc[^}]*' | head -c 300` → OIDC enabled, secrets redacted.

- [ ] **Step 8: RAM gate.** After 10 min idle and again after a TMDB search in the UI: `docker stats --no-stream --format '{{.Name}} {{.MemUsage}}' ryot ryot-db`. Sum ≤ 600 MiB → write numbers into README "Resources". Over → stop the task, leave it deployed but report numbers to the owner (spec decision: move to beefy).

- [ ] **Step 9: Backup.** `scripts/ryot-db-backup.sh`: `set -euo pipefail`, `umask 077`, `mkdir -p ~/backups/ryot`, `docker exec -u postgres ryot-db pg_dump -U ryot -d ryot -Fc --no-acl --no-owner > ~/backups/ryot/ryot-$(date +%F).dump.tmp && mv` to `.dump`, delete dumps older than 14 days (`find -mtime +14 -delete`), exit non-zero if the dump is under 1 KiB. Units like `tower-flash-backup.*`: service `ExecStart=%h/Projects/Docker/Ryot/scripts/ryot-db-backup.sh`, timer `OnCalendar=*-*-* 03:40`, `Persistent=true`. Install: `cp systemd/* ~/.config/systemd/user/ && systemctl --user daemon-reload && systemctl --user enable --now ryot-db-backup.timer`. Test: `systemctl --user start ryot-db-backup.service && ls -l ~/backups/ryot && docker exec -i -u postgres ryot-db pg_restore --list < ~/backups/ryot/ryot-$(date +%F).dump | head -5` → TOC lists `metadata`. Restore recipe in README (from Ryot docs): `docker exec -i -u postgres ryot-db pg_restore -U ryot -d ryot --clean < <dump>` with Ryot stopped.

- [ ] **Step 10: Smoke green.** `Docker/_global/scripts/smoke-test.sh` → Tracker block all PASS, nothing else newly failing.

- [ ] **Step 11: By hand (owner), then verify.** Owner opens the dashboard tile → Holy Grail → Ryot "Sign in with Holy Grail" → becomes Ryot **admin** (first user). Must happen before any household member signs in. Builder verifies afterwards: `docker exec ryot-db psql -U ryot -d ryot -tAc "select count(*), bool_or(lot='admin') from \"user\""` (column name per schema; adjust after looking with `\d "user"`) → `1|t`. `curl -s` POST of a local login/registration GraphQL mutation is refused ("Local authentication is disabled").

- [ ] **Step 12: README + checklist + commits.** README (short, tables): URLs, containers, env (non-secret), OIDC, owner first login, backup/restore, RAM measured, update via `_global/scripts/update-project.sh Docker/Ryot pull backups/…`. Checklist row. Scan staged diff for secrets/mail addresses. Commits:
  - `git add Docker/Ryot && git commit -m "Ryot: watch tracker with Postgres, OIDC and nightly backup"`
  - `git add Docker/Traefik/traefik/dynamic/tracker.yml && git commit -m "Traefik: tracker route, integrations LAN-only"`
  - `git add Docker/Authentik/scripts Docker/Authentik/README.md && git commit -m "Authentik: tracker forward auth, OIDC login and dashboard tile"`
  - `git add Docker/_global && git commit -m "Global: smoke-test and checklist for Ryot"`

**Moved to beefy 2026-10-20** (owner: fastpi stays light). Ryot + ryot-db now in beefy `HomeLab-BeefyServer` `Docker/Ryot` (db bind mount `/srv/appdata/ryot-db`), host port **8010** (DOCKER-USER + ip6tables INPUT drop for all but 192.168.1.2). Same DB (restored from `~/backups/ryot/ryot-move-2026-10-20.dump`, kept on fastpi and beefy), same OIDC client, same URL and slugs. `tracker.yml` → `http://192.168.1.102:8010`, `tracker-wake` (`/gate?port=8010`) after `authentik@file`; `/_i/` has no wake. Backup timer on beefy at 04:10 (inside the 03:55 maintenance wake, `Persistent=true`), `~/backups/ryot` on beefy. fastpi project, containers, volume and timer removed. Smoke: container/version/backup checks in the beefy section; `/_i/` LAN check skipped while beefy sleeps. Authentik provisioning now pipes to beefy (`ssh beefy python3 /tmp/apply-sso-env.py --base /home/buntu/Projects/Docker`). Task 3 (`ryot-go`, DB lookup) must now live in beefy `Docker/Ryot` and its `/go/` route needs the wake gate too.

---

### Task 2: Jellyfin → Ryot webhook per user (beefy) + member onboarding

Plugin choice: **Webhooks by shemanaev** (repo `https://raw.githubusercontent.com/shemanaev/jellyfin-plugin-repo/master/manifest.json`, version `3.10.0.120000`, targetAbi `12.0.0.0`; Ryot auto-detects it). Not the official Webhook plugin: its flat payload carries only the episode's own provider ids, and Jellyfin 12.1 episodes have no Tmdb id, so every episode would fail in Ryot (`crates/services/integration/src/sink/jellyfin_official.rs` wants `SeriesProvider_tmdb`). shemanaev's "Default" format nests `Series` as a full `BaseItemDto` with `ProviderIds`, which Ryot's `jellyfin.rs` reads.

**Files (beefy repo):**
- Modify: `Docker/Jellyfin/docker-compose.yaml` (extra_hosts), `Docker/Jellyfin/README.md`
- Create: `Docker/Jellyfin/scripts/jellyfin_api.py`, `Docker/Jellyfin/scripts/tracker-webhook.py`, `Docker/Jellyfin/scripts/test_tracker_webhook.py`

**Interfaces:**
- Consumes: T1 integration URL `https://tracker.holy-grail.ch/_i/<slug>` (LAN-only).
- Produces: `jellyfin_api.py`: `api(method: str, path: str, body: dict|None=None) -> dict|None` (key from `../secrets/api-key`, header `Authorization: MediaBrowser Token="<key>"`, base `http://localhost:8096`), `user_id(name: str) -> str` (32-hex, `N` format, raises `KeyError` for unknown). `tracker-webhook.py`: pure `upsert_hook(config: dict, user: str, user_id: str, url: str) -> dict`, `remove_hook(config: dict, user: str) -> dict`; CLI `tracker-webhook.py add <jellyfin-user>` (URL read from stdin, never argv), `remove <jellyfin-user>`, `list` (names + users, URLs masked to `…/_i/****`). T3 reuses `jellyfin_api.py`.

- [ ] **Step 1: Keep beefy awake.** `ssh beefy 'sudo touch /run/beefy-keep-awake'`.

- [ ] **Step 2: Failing tests** `test_tracker_webhook.py` (unittest, `python3 -m unittest -v` in `scripts/`):
  - `test_hook_bound_to_user`: `upsert_hook({"Hooks": []}, "anna", "a"*32, "https://tracker.holy-grail.ch/_i/int_x")["Hooks"] == [{"Id": <any non-empty>, "Name": "Tracker anna", "Url": "https://tracker.holy-grail.ch/_i/int_x", "UserId": "a"*32, "Format": "Default", "Events": ["Play", "Pause", "Resume", "Stop", "Progress", "MarkPlayed"]}]` (compare all keys except `Id`).
  - `test_add_is_idempotent_per_user`: upsert twice for "anna" with a new URL → one hook, new URL, same `Id`.
  - `test_other_hooks_untouched`: a foreign hook `{"Name": "Other", …}` and "Tracker bob" survive an upsert/remove for anna.
  - `test_remove_hook`: remove "anna" → only her hook gone; removing an absent user is a no-op.
  - `test_url_must_be_tracker_integration`: `ValueError` for `http://…`, other hosts, or paths not starting `/_i/`.
  - `test_unknown_user_refused`: CLI with a stubbed `user_id` raising `KeyError` exits non-zero, config not POSTed.
  - Run → FAIL (module missing).

- [ ] **Step 3: Implement** `jellyfin_api.py` (urllib, no deps) and `tracker-webhook.py` (CLI loads plugin id by name "Webhooks" from `GET /Plugins`, `GET /Plugins/{id}/Configuration`, `upsert_hook`, `POST` the whole object back). Run tests → PASS.

- [ ] **Step 4: LAN path for the webhook.** `docker-compose.yaml`: add `"tracker.holy-grail.ch:192.168.1.2"` under `extra_hosts` with a one-line reason (router DNS sends it via Cloudflare, where `/_i/` is 403). `cd ~/Projects/Docker/Jellyfin && sudo docker compose up -d` (recreate; tell nobody is streaming: `curl -s -H "Authorization: MediaBrowser Token=\"$(cat secrets/api-key)\"" localhost:8096/Sessions | grep -c NowPlayingItem` → 0 first). Check: `sudo docker exec jellyfin curl -s -o /dev/null -w '%{http_code}' -X POST https://tracker.holy-grail.ch/_i/smoke` → same code as the T1 LAN smoke check, not 403.

- [ ] **Step 5: Install the plugin via API.** `GET /Repositories`, append `{"Name": "shemanaev", "Url": "<manifest>", "Enabled": true}`, `POST /Repositories` (whole list); `POST /Packages/Installed/Webhooks?repositoryUrl=<manifest>`; `sudo docker restart jellyfin`; `GET /Plugins` → `Webhooks 3.10.0.120000 Active`. Note the Name in the shemanaev manifest exactly (check it, the official one is "Webhook").

- [ ] **Step 6: Commit (beefy).** `git add Docker/Jellyfin/docker-compose.yaml Docker/Jellyfin/scripts && git commit -m "Jellyfin: tracker webhook helper and LAN route to tracker"`

- [ ] **Step 7: By hand (owner).** Ryot → Settings → Integrations → Add → **Jellyfin Sink**, metadata provider **TMDB**, username filter empty, "auto-pause on errors" **off** (items without TMDB id would otherwise pause it after 5 failures) → copy the URL. Send it to the builder session (it is a secret; not into git, not into chat logs that get published).

- [ ] **Step 8: Wire the owner.** `ssh beefy 'cd ~/Projects/Docker/Jellyfin/scripts && python3 tracker-webhook.py add tomigorn'` with the URL on stdin → `added Tracker tomigorn`; `python3 tracker-webhook.py list` → one hook, masked URL.

- [ ] **Step 9: Real test (owner plays, builder checks).** One film ≥ 3 min then stop, one episode to the end. Ryot → History shows the film in progress and the **episode under its show** S/E correct. Ryot integration page: last-triggered set, no errors. On failure: `sudo docker logs jellyfin 2>&1 | grep -i webhook | tail` and `docker logs ryot | grep -i integration | tail`.

- [ ] **Step 10: Onboarding doc** in beefy `Docker/Jellyfin/README.md`, section "Tracker (Ryot): add a household member" (table/list, commands):
  1. Member is in Holy Grail (`streaming-users`, automatic on invite) and has signed in to Jellyfin once (OIDC creates the Jellyfin user).
  2. Member signs in to the Tracker tile once (Ryot account created).
  3. Member: Settings → Integrations → Jellyfin Sink, TMDB, auto-pause off, copy URL, send to owner privately.
  4. Owner on beefy: `python3 scripts/tracker-webhook.py add <jellyfin-user>` (paste URL, Enter, Ctrl-D).
  5. Test: member plays 3 min → appears in their Ryot history.
  6. Remove: `tracker-webhook.py remove <user>`; regenerated URL = run `add` again.
  Plus a "Plugins" table row for Webhooks (repo URL, version, config `Jellyfin.Webhooks.xml` holds secret URLs, not in git).

- [ ] **Step 11: Commit + release keep-awake.** `git add Docker/Jellyfin/README.md && git commit -m "Jellyfin: document tracker webhook and member onboarding"`; `ssh beefy 'sudo rm -f /run/beefy-keep-awake'`.

---

### Task 3: "Rate in Tracker" link on Jellyfin web

Plugin: **JavaScript Injector** (n00bcodr), manifest `https://raw.githubusercontent.com/n00bcodr/jellyfin-plugins/main/12/manifest.json`, version `4.0.0.0`, targetAbi `12.0.0.0`. It rewrites the index.html **response** (middleware), so the root-owned `index.html` in the LSIO image is no problem. Not johnpc's Custom JavaScript: deprecated by its author, rewrites index.html on disk (fails here).
Ryot has no route by TMDB id (only `/media/item/<met_id>`), so the redirect endpoint is needed.

**Files:**
- fastpi: Create `Docker/Ryot/go/{app.py,test_app.py,Dockerfile,requirements.txt}`; Modify `Docker/Ryot/docker-compose.yaml`, `.env.example`, `.env`, `README.md`, `Docker/Traefik/traefik/dynamic/tracker.yml`, `Docker/_global/scripts/smoke-test.sh`
- beefy: Create `Docker/Jellyfin/tracker-link/rate-in-tracker.js`, `Docker/Jellyfin/tracker-link/rate-in-tracker.test.mjs`, `Docker/Jellyfin/scripts/tracker-link.py`, `Docker/Jellyfin/scripts/test_tracker_link.py`; Modify `Docker/Jellyfin/README.md`

**Interfaces:**
- Consumes: T1 DB (`metadata` table: `id`, `lot`, `source`, `identifier`; enums stored snake_case: `lot` `movie`/`show`, `source` `tmdb` — from `crates/models/database/src/metadata.rs` and `crates/models/enum/src/media_enums.rs` at v10.5.3); T2 `jellyfin_api.api()`.
- Produces: `GET https://tracker.holy-grail.ch/go/tmdb/<movie|show>/<digits>?title=<t>` → 302. `app.py`: `resolve(kind: str, tmdb_id: str, title: str, lookup: Callable[[str, str], str|None]) -> tuple[int, str]` (status, Location or message). JS: `trackerUrl(item: object, series: object|null) -> string|null` (exported for node, attached to `window` otherwise).

- [ ] **Step 1: Failing tests `go/test_app.py`** (unittest, fake `lookup`):
  - `test_known_movie_redirects_to_item`: lookup `("movie","603") -> "met_abc"` → `(302, "/media/item/met_abc")`
  - `test_known_show_redirects_to_item`: kind `show` → lookup called with `"show"`.
  - `test_unknown_falls_back_to_search`: lookup → None, title `"The Matrix"` → `(302, "/media/search/movie?query=The%20Matrix&source=TMDB")`
  - `test_fallback_encodes_title`: title `"Tom & Jerry #1/2 Ü"` → query fully percent-encoded (`quote(title, safe="")`).
  - `test_non_numeric_id_rejected`: id `"1;drop"` → `(400, …)`, lookup never called.
  - `test_unknown_kind_rejected`: kind `"episode"` → 400.
  - `test_empty_title_falls_back_to_dashboard`: unknown id, no title → `(302, "/")`.
  - Run `cd Docker/Ryot/go && python3 -m unittest -v` → FAIL.

- [ ] **Step 2: Implement `app.py`.** `resolve()` pure; HTTP via `http.server.ThreadingHTTPServer` on :8080, only `GET /go/tmdb/…` and `GET /health`; DB lookup `SELECT id FROM metadata WHERE source = 'tmdb' AND lot = %s AND identifier = %s LIMIT 1` with psycopg 3 (`psycopg[binary]`, pin latest 3.2.x in `requirements.txt`; musllinux aarch64 wheel), DSN from env `RYOT_GO_DSN`. Dockerfile `python:3.13-alpine`, non-root uid 1000. Tests → PASS.

- [ ] **Step 3: Read-only DB role.** One-time (README "Setup"): `docker exec -i ryot-db psql -U ryot -d ryot -c "CREATE ROLE ryot_go LOGIN PASSWORD '<RYOT_GO_DB_PASSWORD>'; GRANT CONNECT ON DATABASE ryot TO ryot_go; GRANT USAGE ON SCHEMA public TO ryot_go; GRANT SELECT ON metadata TO ryot_go;"` (password from `.env`, passed via `-v`/env, not typed into history). Check: `docker exec ryot-db psql -U ryot_go -d ryot -c 'select count(*) from "user"'` → permission denied; `select count(*) from metadata` → a number.

- [ ] **Step 4: Compose + route.** Service `ryot-go` (`build: ./go`, `container_name: ryot-go`, env `RYOT_GO_DSN=postgres://ryot_go:${RYOT_GO_DB_PASSWORD}@ryot-db:5432/ryot`, healthcheck `/health`, networks `ryot_internal` + `traefik_proxy`, `read_only: true`, `cap_drop: [ALL]`). Traefik router `tracker-go`: `Host(tracker) && PathPrefix(/go/)`, priority 15, `authentik@file`, `default-rate-limit@file`, service `http://ryot-go:8080`. Smoke: `running ryot-go`, `check "tracker /go -> sso"` (unauthenticated `/go/tmdb/movie/603` redirects to sso). `docker compose up -d --build`, Traefik log clean, smoke green.

- [ ] **Step 5: Live check.** Owner (or builder via a browser session) opens `https://tracker.holy-grail.ch/go/tmdb/movie/<tmdb id of the T2 test film>` → Ryot item page of that film; an id never watched → Ryot search with the title.

- [ ] **Step 6: Commits (fastpi).**
  - `git add Docker/Ryot && git commit -m "Ryot: tmdb redirect service for the Jellyfin link"`
  - `git add Docker/Traefik/traefik/dynamic/tracker.yml && git commit -m "Traefik: tracker /go route to the redirect service"`
  - `git add Docker/_global/scripts/smoke-test.sh && git commit -m "Global: smoke-test checks the tracker redirect"`

- [ ] **Step 7: Failing JS tests (beefy)** `rate-in-tracker.test.mjs`, run with `sudo docker run --rm -v "$PWD":/w -w /w node:24-alpine node --test tracker-link/` (no node on beefy):
  - `test movie`: `trackerUrl({Type:"Movie", Name:"The Matrix", ProviderIds:{Tmdb:"603"}}, null) === "https://tracker.holy-grail.ch/go/tmdb/movie/603?title=The%20Matrix"`
  - `test episode uses series`: `trackerUrl({Type:"Episode", SeriesId:"s1", ProviderIds:{Tvdb:"1"}}, {Type:"Series", Name:"Dark", ProviderIds:{Tmdb:"70523"}}) === ".../go/tmdb/show/70523?title=Dark"`
  - `test series page`: `{Type:"Series", Name:"Dark", ProviderIds:{Tmdb:"70523"}}` → show URL.
  - `test no tmdb no link`: Movie without Tmdb → `null`; Episode whose series lacks Tmdb → `null`; `{Type:"Audio"}` → `null`.
  - `test title encoded`: Name `"Tom & Jerry #1"` → `title=Tom%20%26%20Jerry%20%231`.
  - Run → FAIL.

- [ ] **Step 8: Implement `rate-in-tracker.js`.** Pure `trackerUrl()` + DOM glue: `document.addEventListener('viewshow', e => …)`; only when `location.hash` starts `#/details`; read `id` from the hash query; `ApiClient.getItem(ApiClient.getCurrentUserId(), id)` (and the series via `SeriesId` for episodes); wait (MutationObserver, 10 s cap) for `.itemExternalLinks` **inside `e.target`** (cached pages stay in the DOM); append `<a is="emby-linkbutton" class="button-link" href=… target="_blank" rel="noopener" data-tracker-link>Rate in Tracker</a>` (", " separator when the block has links), remove `hide`; skip if `[data-tracker-link]` already present. Wrapped in an IIFE; `module.exports` only when `typeof module !== 'undefined'`. Tests → PASS.

- [ ] **Step 9: Upsert into JavaScript Injector.** Tests first, `test_tracker_link.py`: `upsert_script(config: dict, name: str, source: str) -> dict` sets/replaces `CustomJavaScripts` entry `{"Name": "Rate in Tracker", "Script": <source>, "Enabled": true, "RequiresAuthentication": true}`, keeps others, idempotent; `test_requires_auth` (the script uses the session token, serve it from `private.js`). Implement `tracker-link.py` (uses `jellyfin_api.py`, plugin looked up by name "JavaScript Injector"; verify the exact name and config key casing with one `GET /Plugins/{id}/Configuration` before the first POST). Tests → PASS.

- [ ] **Step 10: Install + push.** Keep-awake on. Add repo `n00bcodr` (manifest above) via `/Repositories`, install `JavaScript Injector` 4.0.0.0, `sudo docker restart jellyfin`, `python3 scripts/tracker-link.py` → `upserted Rate in Tracker`. Check: `curl -s localhost:8096/web/index.html | grep -c JavaScriptInjector` → ≥ 1.

- [ ] **Step 11: By hand (owner).** Jellyfin web (desktop and phone browser), film page → "Rate in Tracker" next to the TMDB/IMDb links → opens the Ryot item; episode page → opens the show; a home video without TMDB → no link. Back/forward navigation does not duplicate the link.

- [ ] **Step 12: README + commits (beefy).** Plugins table row (JavaScript Injector, repo, version, why not johnpc), "Rate in Tracker" section (what, update = edit JS, run tests, `tracker-link.py`). `git add Docker/Jellyfin/tracker-link Docker/Jellyfin/scripts && git commit -m "Jellyfin: Rate in Tracker link via JavaScript Injector"`; `git add Docker/Jellyfin/README.md && git commit -m "Jellyfin: document the Rate in Tracker link"`. Keep-awake off.

---

### Task 4: LocalRecs on Jellyfin — DROPPED by owner 2026-10-20 (revisit when a clean Jellyfin 12 build exists)

The spec's plugin (rdpharr) does not support Jellyfin 12 (author: "will not be updated for Jellyfin 12"; latest 0.6.1.0, targetAbi 10.11.9.0). The only 12.x build is the fork `crystal-coding-time/jellyfin-plugin-localrecs` (manifest `https://raw.githubusercontent.com/crystal-coding-time/jellyfin-plugin-localrecs/main/manifest.json`, 0.9.4.0, targetAbi 12.0.0.0, "tested 12.0, 12.1, 12.2"). It creates two **virtual libraries per user** (symlinks under the plugin dir), **rewrites every user's library access to an explicit list**, and refreshes at **every Jellyfin start** (= every beefy wake) and daily 04:00. Only build after the owner says yes.

**Files (beefy):** Modify `Docker/Jellyfin/README.md`.

- [ ] **Step 1: Backup first.** Keep-awake on. `sudo cp -a /srv/appdata/jellyfin/data/jellyfin.db{,.bak-$(date +%F)-pre-localrecs}` and `GET /Users` policies saved to `~/backups/jellyfin-user-policies-<date>.json` on beefy (mode 600; holds user names, not in git).
- [ ] **Step 2: Install** repo + plugin 0.9.4.0 via API as in T2 Step 5, restart, `GET /Plugins` → Active. Default settings (spec).
- [ ] **Step 3: HDD check.** Before and during the first refresh: `sudo hdparm -C /dev/sdX` for the pool disks (names from `Docker/Movie-Downloads/README.md` storage section) and the refresh duration from Jellyfin's scheduled task history. If the refresh or the new libraries' scan spins the disks, stop and report to the owner (option then: drop the startup trigger of "Refresh Local Recommendations", keep a daily one at 04:10 inside beefy's 04:05-04:25 maintenance window).
- [ ] **Step 4: Verify.** Owner home screen shows "Recommended Movies (tomigorn)" / "Recommended Shows (tomigorn)" rows; other users' libraries not visible to the owner and vice versa (check `GET /Users/{id}` → `Policy.EnabledFolders`). Watch Continue Watching / Next Up for duplicates (known issue); note in README.
- [ ] **Step 5: README + commit.** Plugins table row, what it changes (library access!), rollback (uninstall plugin, delete the virtual libraries, restore policies from Step 1 JSON). `git commit -m "Jellyfin: LocalRecs fork for home screen recommendations"`. Keep-awake off.

---

### Task 5: Docs, README, memory

**Files:** fastpi `README.md` (project list), `Docker/Ryot/README.md` (final pass), `Docker/Traefik` docs if they list routes, `Server/` none; beefy `Docker/MEDIA-STACK-TODO.md` (open items); memory `~/.claude/projects/-home-pi/memory/watch-tracker-project.md` + one line in `MEMORY.md`.

- [ ] **Step 1:** fastpi repo `README.md`: Ryot row (what, URL), like the other projects. Check every doc that lists apps on the dashboard or Traefik routes (`grep -rln "requests.holy-grail.ch" --include=*.md Docker Server`) and add Tracker where Requests is listed.
- [ ] **Step 2:** beefy `MEDIA-STACK-TODO.md`: open items (one-time import of old Jellyfin history via Ryot's Jellyfin importer, if wanted; Ryot recommendations per c1; LocalRecs per c2).
- [ ] **Step 3:** Memory file: what/where, versions (Ryot v10.5.3, Jellyfin 12.1, plugins + versions), gotchas (official Webhook plugin breaks episodes; OIDC auto-create needs `USERS_ALLOW_REGISTRATION=true`; first OIDC user = admin; `/_i/` LAN-only + Jellyfin `extra_hosts`; webhook URL = secret; recommendations are Pro), RAM measured, backup path. `MEMORY.md` line: `- [Watch tracker (Ryot)](watch-tracker-project.md) — tracker.holy-grail.ch on fastpi; Jellyfin Webhooks (shemanaev) per user; Rate-in-Tracker via JS Injector; …`.
- [ ] **Step 4:** Smoke test green, Traefik log clean, `git status` in both repos clean except unrelated files. Commits: `git commit -m "Ryot: README list entry and doc pass"` (fastpi), `git commit -m "Jellyfin: tracker open items"` (beefy). No push.

---

## Owner steps (by hand), in order

1. Answer c1–c3 (below the plan, in the report).
2. Create the TMDB API Read Access Token (if c3 = yes) and put it in `Docker/Ryot/.env` `MOVIES_AND_SHOWS_TMDB_ACCESS_TOKEN=` (or hand it over privately).
3. First Ryot login (becomes admin) — T1 Step 11.
4. Create your Jellyfin Sink, auto-pause off, hand over the URL — T2 Step 7.
5. Play a film and an episode — T2 Step 9.
6. Click "Rate in Tracker" on film/episode/home-video pages — T3 Step 11.
7. Check the LocalRecs rows — T4 Step 4.


## Owner answers 2026-10-20
- Recommendations: option (b), no Ryot Pro; README says Seerr's Similar/Recommended is the recommendation source.
- LocalRecs: dropped, revisit later.
- TMDB: owner enrolled; API Read Access Token at `/home/pi/secrets/tmdb.token` (600) → `MOVIES_AND_SHOWS_TMDB_ACCESS_TOKEN` via `.env`, never in git.
