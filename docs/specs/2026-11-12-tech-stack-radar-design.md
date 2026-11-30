# Tech-stack radar — design (2026-11-12)

## Intent
The owner wants a showcase of everything he runs and knows (languages, hardware/devices, devops/sysops, deployed services), nicer than the Galaxus tech radar, to open on his phone and show people. Every item has a short description (tap on phone, hover on desktop). Only user: tomigorn (group homelab-users), over the internet behind the Holy Grail login.

## Decided by the owner
- Self-hosted, behind Authentik, static is fine; tool = best pick from the comparison (notes page `tech-stack-visualisation-tools`), **RAM/resources weighted highest**.
- Content scope (owner's list): programming languages; hardware (fastpi always-on, beefy + tower sleep and wake by WoL, load split between them); devops/sysops; deployed services (WireGuard, Authentik SSO/AD/LDAPS, Cloudflare, GoDaddy domain, No-IP, DuckDNS, Docker, Cup, security monitoring, …); devices (Bazzite gaming PC, MacBook, Bambu Lab 3D printer, Sony TV, Apple TV).
- "Implement, do all that is needed, deploy" — no further questions.

## Builder's calls (mine)
- **Tool: AOE Technology Radar** (`aoe_technology_radar`, npm, Apache-2.0, pinned exact version + lockfile). Why with resources weighted: every candidate that looks good is a static build, so runtime cost is the same tiny static server; AOE is the best-looking one with tap-through item pages and zero third-party hosts. Its Node build runs only when content changes, inside a Docker build stage, and leaves no Node at runtime.
- **Runtime:** own `caddy:alpine` container `tech-radar` (measured: Notes/Server-Specs caddy use ~12 MB RAM), `mem_limit: 32m`, read-only, cap_drop ALL + NET_BIND_SERVICE, no-new-privileges, non-root uid from the repo's uid map, network `traefik_proxy`, no host ports. Built output baked into a small image (multi-stage: node build → caddy:alpine with `/srv`), so no source or Node in the running container. RAM over a shared server: not merged into the Notes caddy (Notes is owner-research, coupling two projects for ~12 MB RAM is not worth it).
- **Build RAM guard:** the Node stage builds once per change; check available RAM before building (resource floor rule) and prune the build cache after.
- **Project:** `Docker/Tech-Radar/` (four standard files, `radar/` content folder, `config.json`, `Dockerfile`, `Caddyfile`, README, tests).
- **Host:** `stack.holy-grail.ch`. Traefik dynamic file `tech-radar.yml` like `activity.yml`: outpost callback router, `authentik@file`, `default-rate-limit@file`, secure headers with a strict CSP (`default-src 'self'`; extend only for what the AOE build needs, verified in the browser). Cloudflare public hostname = owner's step (dashboard-managed tunnel).
- **Authentik:** new proxy app via `provision-admin-sso.py` (same as Activity) and bound to homelab-users via `provision-media-groups.py` `USER_APPS`; tile via `dashboard-look.py` in section "Utilities" with description "My tech stack" and a FontAwesome icon. Tests updated in the existing test files.
- **Radar layout:** quadrants = Languages & frameworks / Hardware & devices / DevOps & sysops / Deployed services. Rings = experience: **Production** (runs 24/7 here), **Daily use** (used regularly, not a hosted service), **Learning** (tried / being learned), **Retired** (replaced, kept for history). Tags: `fastpi`, `beefy`, `tower`, `security`, `media`, `network`, `sso`, `monitoring`, `device`.
- **Content:** ~40–60 items written from the repos' own docs (accurate, no guessing). Each description 2–4 short lines: what it is, what it does here, one impressive fact (e.g. "Traefik fails closed; blackbox alerts on every public route"). Hardware items explain the power model (fastpi always on; beefy/tower sleep, the Waker wakes them in ~45 s; beefy does media/transcode, fastpi the edge).
- **Privacy (public repo):** no IPs, no mail addresses, no real names, no secrets, no internal-only hostnames beyond what the repo already publishes. `tomigorn` is the public GitHub handle and may appear.
- **Branding:** title "Holy Grail — Tech Stack", dark theme, own colours in `config.json`; no AOE logo/social links to third parties.
- **Repo rules:** CUSTOMIZATIONS row, post-update check (`post-update.d/Tech-Radar.sh`: container healthy, `/` 200 through Traefik internally, a known item page exists), smoke-test entry, checklist row ❌, README.

## Non-goals
- No D2 architecture diagram yet (follow-up if the owner wants it).
- No live data, no server code, no editing UI.

## Anti-goals
- Any third-party request from the page (CDN, fonts, analytics).
- Node or build tooling left running on fastpi; a build that breaches the RAM floor.
- Leaking personal or network details into the public repo.

## Tests that matter
- Content lint (Python or shell, run in the test suite): every item has `title`, valid `ring`, valid `quadrant`, non-empty description; no IPv4 addresses, no `@` mail addresses in `radar/`.
- Build produces `index.html` and one page per item; no `http(s)://` asset references to other hosts in the built HTML/JS/CSS (except plain links in descriptions).
- Deployed: unauthenticated request → Authentik redirect; internal request → 200; container RAM < 32 MB.
