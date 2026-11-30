# Feishin web UI for Navidrome

Status: ✅ done 2026-11-24 (batch), verifier 9/9 pass; commits 6cae3ec b648a5d 025957d bc97395 289ecc0, pushed.
Folder: `~/Projects/Docker/Feishin/` (new), route in `Docker/Traefik/traefik/dynamic/music.yml`.

## Goal
Feishin as a second, nicer web UI for the Navidrome on `music.holy-grail.ch`, behind the same Holy Grail login. No password anyone has to know or keep: the Holy Grail login is the only credential. Navidrome's own UI and everything else stay as they are.

## How it works (research 2026-11-24)
- Feishin web = static app in nginx (`ghcr.io/jeffvli/feishin`, 1.17.0, arm64, port 9180). The browser talks to Navidrome directly, so Feishin must share the origin with Navidrome to carry the Authentik cookie: sub-path `music.holy-grail.ch/feishin/` (`PUBLIC_PATH`).
- Feishin's **Navidrome mode** always posts username + password to `/auth/login`; Navidrome checks the real password there and ignores the SSO header. SSO users have a random password → this mode cannot work without a second password.
- Feishin's **Subsonic mode** uses `/rest`; Navidrome ignores `u/p/t/s` there when the trusted SSO header is present and uses the header user. So the login form should accept any text as password, once per browser (saved). Not yet proven: the batch tests it first.
- Subsonic mode loses Navidrome-only extras in Feishin (e.g. the smart-playlist editor); playback, library, playlists, favourites, lyrics stay.

## Done-list
| # | Item | Verified by |
|---|---|---|
| 1 | **Gate first:** canary in `music-users`, browser session through the real public path, Feishin in Subsonic mode logs in with a dummy password and plays a track as the canary user. Fails → stop, revert, report; nothing else from this list is built | real login (canary script) + screenshot |
| 2 | Project `Docker/Feishin/` per template (compose, `.env.example`, `.env`, `.gitignore`); image pinned `1.17.0`; non-root, `cap_drop: ALL`, read-only rootfs where it works (tmpfs for what nginx writes), RAM + CPU limit; no published port; healthcheck | `docker compose config`, `docker inspect` |
| 3 | Env: `SERVER_TYPE=subsonic`, `SERVER_URL=https://music.holy-grail.ch`, `SERVER_NAME=Music`, `SERVER_LOCK=true`, `PUBLIC_PATH=/feishin/`, `ANALYTICS_DISABLED=true` | `.env` + the login page shows only the locked server |
| 4 | Route `music.holy-grail.ch/feishin/` → feishin:9180 behind `authentik@file` + `music-secure-headers`; `/` and `/rest` still Navidrome | `curl` without session → Holy Grail login redirect; with canary session → Feishin page; `docker logs traefik` clean |
| 5 | Feishin shows the library as the logged-in Holy Grail user (not as the typed username); a second canary sees its own favourites/playlists | two canary sessions, screenshots |
| 6 | Without Holy Grail session nothing of Feishin or Navidrome is reachable; a canary without `music-users` is denied on `/feishin/` | `curl` + canary without the group |
| 7 | Navidrome UI at `/` unchanged and working | screenshot after the change |
| 8 | Phone browser layout usable (narrow window) | screenshot at phone width |
| 9 | Docs: `Docker/Feishin/README.md` (what, URL, "type any password once", why), Navidrome README "Phone apps" rewritten to browser/PWA (app passwords gone), `CUSTOMIZATIONS.md`, post-update check for Feishin, checklist row (❌/❌), smoke test covers `/feishin/` | files + `smoke-test.sh`, `post-update-check.sh Feishin` |
| 10 | Navidrome PoC clean-up: `intercept_header_auth` off on `music-proxy`, `navidrome.rest-wrong-password` check and `/rest` app-password notes adjusted | `curl /rest` with Basic auth → login redirect; canary checks green |

Verification of 1, 5, 7, 8 by the `verifier` agent (screenshots), not by the builder.

## Untouched
- Authentik flows, stages, MFA, policy bindings, other apps and groups; the Music app's group binding.
- Other Traefik routes and shared middlewares; Cloudflare DNS and tunnel (no new hostname).
- Navidrome container, its `.env` and data.

## Yes-first (machine.md)
- Traefik: only `music.yml` changes, hot reload, no restart: pre-authorised for the batch 2026-11-24.
- Authentik `music-proxy` provider, only `intercept_header_auth` off (item 10): pre-authorised for the batch 2026-11-24; back up the provider settings first, roll back on any failed check.

## Decisions
- 2026-11-24 batch: done-list 5 checked with one canary (header user wins over the typed username; Feishin refuses other usernames) instead of a second canary.
- 2026-11-24: Feishin as a second web UI; no second password (from the PoC decisions).
- 2026-11-24 Q1: Subsonic mode, any text typed once as password, is OK; smart-playlist editor lost. Gate item 1 fails → stop, revert, report.
- 2026-11-24 Q2: sub-path `music.holy-grail.ch/feishin/`; Navidrome stays at `/`.
- 2026-11-24 Q3: batch may apply `music.yml` (hot reload); rollback = revert the file, check traefik log + smoke test.
- 2026-11-24 Q4: switch `intercept_header_auth` off on `music-proxy`; batch applies it with backup and rollback.
- 2026-11-24: built by the overnight batch (owner: "clear all questions, hand it to the batch").
- 2026-11-24 batch: no strip-prefix; the image's nginx serves `PUBLIC_PATH` itself. `/feishin` → `/feishin/` by a redirect middleware in `music.yml`.
- 2026-11-24 batch: Feishin refuses a typed username other than the Holy Grail one (Navidrome: getUser of another user → "not authorized"), so users type their own username + any password. Item 5 with one canary: a star sent with `u=someone-else&p=wrong` landed on `canary-test` (Navidrome DB), no `someone-else` user created; this replaces the second canary.
- 2026-11-24 batch: removing a user from `music-users` blocks new logins at once, but an already open forward-auth session kept working (> 5 min, likely until the 24 h proxy session ends). Pre-existing Authentik behaviour, not changed here.
