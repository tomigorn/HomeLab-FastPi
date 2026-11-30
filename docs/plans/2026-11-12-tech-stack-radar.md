# Tech-Stack Radar Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A static AOE Technology Radar of the owner's tech stack at `https://stack.holy-grail.ch`, behind the Holy Grail login (homelab-users), with a tile on sso.holy-grail.ch.

**Architecture:** `Docker/Tech-Radar/` holds the radar sources (Markdown items, `config.json`, `about.md`). A multi-stage Dockerfile builds them with the pinned `aoe_technology_radar` (Node stage) and copies the static output into a `caddy:alpine` image; the running container has no Node and no sources. Traefik routes the host with `authentik@file`; Authentik gets a proxy app bound to homelab-users.

**Tech Stack:** aoe_technology_radar 4.6.1 (Next.js static export), node:22-alpine (build stage only), caddy:alpine, Traefik file provider, Authentik provisioning scripts (Python), Python unittest for lint/build tests.

**Spec:** `docs/superpowers/specs/2026-11-12-tech-stack-radar-design.md`

## Global Constraints
- Repo is public: no IPs, no mail addresses, no real names, no secrets in any committed file. `tomigorn` allowed.
- Commit prefix `Tech-Radar: …` (several projects: `Tech-Radar, Traefik: …`), one-line messages, explicit paths in `git add`.
- Container: `mem_limit: 32m`, `read_only: true`, `cap_drop: [ALL]`, `cap_add: [NET_BIND_SERVICE]`, `no-new-privileges:true`, `user:` next free uid from `Docker/_global/docs/container-hardening.md` uid map (add the row), network `traefik_proxy` only, no host ports, tmpfs `/tmp`, `XDG_CONFIG_HOME=/tmp`, `XDG_DATA_HOME=/tmp` (copy `Docker/Server-Specs/docker-compose.yaml` layout and banner style; template files in `Docker/`).
- `aoe_technology_radar` pinned to exact `4.6.1` with a committed `package-lock.json`; `npm audit` result noted in README.
- Quadrant ids: `languages`, `hardware`, `devops`, `services`. Ring ids: `production`, `daily`, `learning`, `retired` (titles Production / Daily use / Learning / Retired).
- `basePath` `/`, `baseUrl` `https://stack.holy-grail.ch`, no `social` links, no `imprint`, no `jsFile`, no `editUrl`.
- Before any `docker build`: `free -m` available ≥ 1500 MB RAM, else stop and report. After build: `docker builder prune -f` (dangling cache only).
- One-off test containers only via `bash /usr/local/libexec/fastpi/ctest.sh`; no bare `docker run`.
- Checklist row in `Docker/_global/checklist.md` with ❌ ❌ and empty other columns; never ✅.

## Review Focus
- A blip/item page opened directly by URL (`/hardware/fastpi/` style, no `.html`) must load, not 404 → Caddy `try_files {path} {path}/index.html {path}.html` + test on the built image.
- Phone width (390 px): radar and item list readable, tap on an item opens its description → Playwright screenshot check in Task 4.
- A third-party asset reference sneaking in (fonts, CDN) → build test greps output for `src=`/`href=` to `http(s)://` other hosts in `.html/.js/.css` (description links in item bodies excluded by only scanning attributes in `<link>`/`<script>`/`<img>` and `url(` in CSS).
- Unauthenticated internet request must not see content → verify 302 to Authentik in Task 4.
- An item with a typo in `ring`/`quadrant` silently disappears → `techradar build --strict` plus the lint test.

---

### Task 1: Project scaffold, build image, lint and build tests

**Files:**
- Create: `Docker/Tech-Radar/{docker-compose.yaml,.env.example,.env,.gitignore,Dockerfile,Caddyfile,package.json,package-lock.json,config.json,about.md,README.md}`, `Docker/Tech-Radar/public/{logo.svg,favicon.ico}` (simple own SVG logo "Holy Grail · Tech Stack"; favicon may be generated from it), `Docker/Tech-Radar/radar/2026-11-12/fastpi.md` (one seed item)
- Create: `Docker/Tech-Radar/tests/test_content.py`, `Docker/Tech-Radar/tests/test_build.py`
- Modify: `Docker/_global/docs/container-hardening.md` (uid row), `Docker/_global/checklist.md` (row), `.gitignore` of the project ignores `node_modules/`, `build/`, `.next/`, `out/`, `.env`

**Interfaces:**
- Produces: image `tech-radar:local`, container `tech-radar` listening on `:80` on `traefik_proxy`; item format `radar/<YYYY-MM-DD>/<id>.md` with front matter `title`, `ring`, `quadrant`, `tags` (list) and a Markdown body; `tests/test_content.py` exposes `QUADRANTS`, `RINGS`, `TAGS` sets used by Task 2.

- [ ] **Step 1: Write failing tests**
  - `test_content.py` (`python3 -m unittest`): for every `radar/**/*.md`: front matter parses; `ring in RINGS`; `quadrant in QUADRANTS`; every tag in `TAGS = {"fastpi","beefy","tower","security","media","network","sso","monitoring","device","dev"}`; body has ≥ 1 non-empty line; whole file matches no `\b\d{1,3}(\.\d{1,3}){3}\b` and no `[\w.+-]+@[\w-]+\.[\w.]+`; `config.json` quadrant ids == `QUADRANTS`, ring ids == `RINGS`, `basePath == "/"`, no `social`/`jsFile`/`imprint` keys.
  - `test_build.py` (skipped unless env `TECH_RADAR_BUILD_DIR` points at extracted `/srv` of the image): `index.html` exists; for each item `<quadrant>/<id>/index.html` or `<quadrant>/<id>.html` exists; no `<script src`, `<link href`, `<img src` or CSS `url(` pointing at `http://`/`https://` hosts.
- [ ] **Step 2: Run** `python3 -m unittest discover -s Docker/Tech-Radar/tests` → FAIL (no files).
- [ ] **Step 3: Implement scaffold.** Dockerfile: stage `build` `node:22-alpine`, `npm ci`, `npm run build` (`techradar build --strict`), output dir as the package produces it (check after first build: `build/`); stage `caddy:alpine`, `COPY --from=build <out> /srv`, `COPY Caddyfile /etc/caddy/Caddyfile`. Caddyfile: `:80`, `root * /srv`, `try_files {path} {path}/index.html {path}.html`, `file_server`, `encode gzip`, `header -Server`. Compose `build: .`, `image: tech-radar:local`, healthcheck `wget -q --spider http://127.0.0.1/` (busybox in caddy:alpine).
- [ ] **Step 4: Build** (RAM check first) `docker compose --project-directory Docker/Tech-Radar build`, extract `/srv` (`docker create` + `docker cp` into `~/.cache/claude-work/tech-radar-srv`, then `docker rm` that created container), run both tests with `TECH_RADAR_BUILD_DIR` set → PASS. Note image size (disk) and the `npm audit` summary in README.
- [ ] **Step 5: Commit** `Tech-Radar: static AOE radar project with build and content tests`.

### Task 2: Radar content

**Files:**
- Create: `Docker/Tech-Radar/radar/2026-11-12/*.md` (40–60 items), finalise `about.md`
- Test: `Docker/Tech-Radar/tests/test_content.py` (add `test_required_items`)

**Interfaces:**
- Consumes: item format and `QUADRANTS`/`RINGS`/`TAGS` from Task 1.

- [ ] **Step 1: Failing test** `test_required_items`: these ids exist (file stem): `rust`, `python`, `bash`, `fastpi`, `beefy`, `tower`, `bazzite-pc`, `macbook`, `bambu-lab`, `sony-tv`, `apple-tv`, `docker`, `cup`, `security-monitoring`, `wake-on-lan`, `traefik`, `cloudflare`, `authentik`, `ldaps`, `wireguard`, `godaddy`, `no-ip`, `duckdns`, `crowdsec`, `adguard`, `jellyfin`; each in the expected quadrant (languages: rust, python, bash; hardware: the 8 devices/hosts; devops: docker, cup, security-monitoring, wake-on-lan; services: the rest).
- [ ] **Step 2: Run** → FAIL.
- [ ] **Step 3: Write items** from the repos' own docs only (fastpi `~/Projects` READMEs, `Server/`, `Docker/*/README.md`, notes site `/home/pi/notes/docs`; beefy repo read-only via `ssh beefy-direct 'cat ~/Projects/…'`; tower via `~/HomeLab-Unraid-Tower`). Never `ssh beefy` (wakes it). Description: 2–4 short lines: what it is, its job here, one concrete impressive fact. Hardware items cover the power model: fastpi always on (edge + monitoring), beefy (media/transcoding, sleeps, woken by the Waker in ~45 s), tower (Unraid NAS, sleeps, WoL). Add further real items (e.g. Prometheus, Grafana, Alertmanager, Home Assistant, Audiobookshelf, Nextcloud, Unraid, mergerfs, gitleaks, Trivy, ClamAV, Portainer, Watchtower→Cup history as `retired` if documented, Next.js/TypeScript only if the repos use them). Rings: `production` = runs 24/7 here; `daily` = devices/tools used regularly; `learning`; `retired`. `about.md`: 4–6 lines on what the radar shows and the ring meanings.
- [ ] **Step 4: Run** content test → PASS; rebuild image (RAM check) and `test_build.py` → PASS.
- [ ] **Step 5: Commit** `Tech-Radar: radar items for languages, hardware, devops and services`.

### Task 3: Routing, SSO app, tile, checks, docs

**Files:**
- Create: `Docker/Traefik/traefik/dynamic/tech-radar.yml`, `Docker/_global/post-update.d/Tech-Radar.sh`
- Modify: `Docker/Authentik/scripts/provision-admin-sso.py` (app `tech-radar`, "Tech Stack", proxy `https://stack.holy-grail.ch`, same pattern as Activity lines ~184–187), `Docker/Authentik/scripts/provision-media-groups.py` (`USER_APPS["tech-radar"] = HOMELAB_USERS`), `Docker/Authentik/scripts/dashboard-look.py` (`"tech-radar": ("Utilities", "My tech stack", "fa://fa-layer-group")`), their tests `test_provision_media_groups.py`, `test_dashboard_look.py`; `Docker/CUSTOMIZATIONS.md` (row), `Docker/_global/scripts/smoke-test.sh` (entry like the other static sites), project `README.md`, any repo-level service list/README that lists projects.

**Interfaces:**
- Consumes: container `tech-radar:80` on `traefik_proxy` (Task 1).

- [ ] **Step 1: Failing tests:** `test_provision_media_groups.py` expects `USER_APPS` to include `"tech-radar": "homelab-users"` and the binding plan to include `tech-radar`; `test_dashboard_look.py` adds `test_tech_radar_has_section_description_and_icon` asserting `("Utilities", "My tech stack", "fa://fa-layer-group")`.
- [ ] **Step 2: Run** `python3 -m unittest` in `Docker/Authentik/scripts` → FAIL.
- [ ] **Step 3: Implement** script changes; Traefik file copied from `activity.yml` structure: routers `tech-radar-outpost` (PathPrefix `/outpost.goauthentik.io/`, priority 10, service `authentik@file`) and `tech-radar` (priority 1, middlewares `authentik@file`, `default-rate-limit@file`, `tech-radar-secure-headers`), headers as activity plus `contentSecurityPolicy` `default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; script-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'` (tighten in Task 4 if the build allows), `Cache-Control: private, max-age=300`; service `http://tech-radar:80`. Post-update check: container healthy, `wget` from Traefik's network to `http://tech-radar/` → 200 and `/hardware/fastpi/` (or the built path) → 200, mem limit set. CUSTOMIZATIONS row: what (static AOE radar build), where, reapply (`docker compose … build && up -d`), verify (post-update check), update risk (AOE/Next.js major changes output paths).
- [ ] **Step 4: Run** unit tests → PASS; `bash -n` on the new shell script.
- [ ] **Step 5: Commit** in two commits: `Authentik: Tech Stack app for homelab-users with Utilities tile` and `Tech-Radar, Traefik, Global: route, post-update check, customization row`.

### Task 4: Deploy and verify

- [ ] `docker compose --project-directory Docker/Tech-Radar up -d`; `docker logs traefik --since 2m` shows no error for `tech-radar`.
- [ ] Run the Authentik provisioning (the same way Activity was provisioned: `Docker/Authentik/scripts/` README / CUSTOMIZATIONS row for provision-admin-sso.py, provision-media-groups.py, dashboard-look.py) and verify the app, the homelab-users binding and the tile exist.
- [ ] `bash Docker/_global/post-update.d/Tech-Radar.sh` → pass; `Docker/_global/scripts/smoke-test.sh` → no new failures.
- [ ] Internal route check through Traefik with Host header (`curl -sk --resolve stack.holy-grail.ch:443:127.0.0.1 https://stack.holy-grail.ch/ -o /dev/null -w '%{http_code} %{redirect_url}'`) → 302 to sso.holy-grail.ch.
- [ ] Playwright against the container directly on `traefik_proxy` (or the extracted build served locally) at 390×844 and 1440×900: homepage radar renders, tap an item → its description page; browser console shows no CSP violations and no requests to other hosts. Tighten the CSP if `'unsafe-inline'` isn't needed; re-check.
- [ ] `docker stats --no-stream tech-radar` → RAM < 32 MB; record measured value in README.
- [ ] Report: Cloudflare public hostname `stack.holy-grail.ch` → Traefik is the owner's step (same as for activity).
