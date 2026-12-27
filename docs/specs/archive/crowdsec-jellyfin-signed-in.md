# CrowdSec: signed-in Jellyfin traffic is never counted

Owner OK 2026-12-27 (option A). Done 2026-12-27.

## Problem
A Jellyfin app start (Moonfin: about 50 `/Items/<id>` fetches in 5 s) trips `crowdsecurity/http-crawl-non_statics`; the 4 h ban then turns every request into 403 (downloads failed as "Asset loader error"). Happened 2026-12-26 22:40 and 2026-12-27 07:56. `local/requests-signed-in` only covered routers behind Authentik; Jellyfin apps sign in with Jellyfin tokens.

## What it does
`Docker/CrowdSec/config/parsers/requests-signed-in.yaml`, second expression: routers `jellyfin@file` and `jellyfin-stream@file`, a backend in the line (Jellyfin itself answered) and status 2xx, except the paths Jellyfin serves without login (`/web/`, `/Branding/`, `/System/Info/Public`, `/System/Ping`, `/Users/Public`, `/QuickConnect/`, `/Startup/`, `/health`, any `/Images/`). Jellyfin answers a request without a valid token with 401, so a 2xx outside those paths means signed in.

## Done-list
- ✅ Jellyfin 2xx item fetch and stream 206: whitelisted; 150-line app-start burst feeds no scenario
- ✅ Still counted: Jellyfin 401/404, middleware 403, public info, images, web client, public users, `music-jellyfin@file`, a 150-line 401 burst
- ✅ Existing checks unchanged (`tests/test_requests_whitelist.sh`, 37 PASS)
- ✅ Live: file changed in place, CrowdSec reloaded and restarted, parser loaded

## Decisions
- 2026-12-27 option A (Jellyfin's own 2xx as the sign-in marker) over B (only Moonfin's start-up paths, breaks with app updates) and C (higher threshold, weakens every site).
