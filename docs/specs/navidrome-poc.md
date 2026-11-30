# Navidrome PoC on fastpi

Status: 🔨 live 2026-11-23 (verified, see ✅ below); phone = browser (works); next feature: Feishin web UI; open: the real library.
Folder: `~/Projects/Docker/Navidrome/`.

## Goal
Navidrome as the music server on fastpi for ~5 users (6 at peak), Holy Grail (Authentik) the only login, in the browser and in phone apps. Movable later to beefy or a new Pi: same compose, same `/music` mount, copy the data folder.

## Done-list
| # | Item | Verified by |
|---|---|---|
| ✅ 1 | Project `Docker/Navidrome/` per template (compose, `.env.example`, `.env`, `.gitignore`); image pinned; non-root, `cap_drop: ALL`, read-only rootfs; RAM limit 768 MB, CPU limit; no published port | `docker compose config`, `docker inspect` |
| ✅ 2 | Music at `/mnt/seagate-black/library/music` (HDD), mounted read-only at `/music`; DB and cache on NVMe (`./data`) | `docker inspect` mounts; write attempt in `/music` fails |
| ✅ 3 | Public-domain test tracks in the library, scanned, with cover art | Subsonic `getAlbumList2` lists them |
| ✅ 4 | `music.holy-grail.ch` via Traefik + Authentik forward auth; app "Music", only group `music-users` | Browser without session → Holy Grail login; canary in `music-users` → Navidrome web UI as that user (screenshot); canary without the group → denied |
| ✅ 5 | Users auto-created from the Authentik username; no Navidrome password in use | Canary login creates its Navidrome user; Navidrome login form never shown |
| ✅ 6 | Navidrome trusts the user header only from Traefik; direct access to the container with a forged header gets no session | `curl` from another container to `navidrome:4533` with forged header → 401 / login |
| ✅ 7 | `/rest` (Subsonic API) with HTTP Basic auth = Authentik username + app password: ping, browse, cover art, stream work; wrong or no credential → 302 to the Holy Grail login (Authentik's documented behaviour), never Navidrome data | `curl` against `music.holy-grail.ch/rest/...` (LAN, then public path) |
| ✅ 8 | Default transcoding Opus 192 kbps for apps; original selectable in the app | `curl stream` returns Opus; with `format=raw` the original |
| 🗑️ 9 | (scratched 2026-11-24: app passwords are a second credential) Apps: Android Symfonium (basic-auth option), iPhone Amperfy (free, custom header `Authorization: Basic …`); Narjo as the iPhone fallback | ✋ owner: login with app password, browse, cover, play, on mobile data |
| ✅ 10 | Resources: first scan and 6 parallel streams stay under the RAM limit, fastpi keeps its headroom | `docker stats` during the test |
| ✅ 11 | Docs: project README (setup, app setup for users incl. app password), `Docker/CUSTOMIZATIONS.md` entry, post-update check entry, checklist row (❌/❌), smoke test green | Files + `smoke-test.sh`, `post-update-check.sh` |
| ✅ 12 | Public path works once the Cloudflare route exists | owner added the route 2026-11-23; then `curl` through the public hostname: web → login redirect, `/rest` → 401 |

## Untouched
- Authentik login, enrollment and recovery flows, stages, MFA; other apps and their bindings; existing groups (only the canary changes membership, reset at the end).
- Jellyfin (beefy) and Audiobookshelf; `/mnt/seagate-black/library/audiobooks` and `podcasts`.
- Other Traefik routes and shared middlewares.

## Yes-first (machine.md)
- Authentik provider/app/group binding and the Traefik route going live: owner's explicit yes before applying.
- Cloudflare tunnel route: owner, in the dashboard.

## Decisions
- 2026-11-23: Navidrome, on fastpi; SSO a must, a second credential is a deal breaker; start from an empty folder.
- 2026-11-23: apps: Claude picks one known-good app per platform; if none passes the Basic-auth test → stop, fall back to Jellyfin on beefy.
- 2026-11-23: access: new group `music-users`, granted by hand.
- 2026-11-23: music lives at `/mnt/seagate-black/library/music`, read-only at `/music`; PoC uses public-domain tracks until the owner copies the real library (source and size still open).
- 2026-11-23: default transcoding Opus 192 kbps for remote streams, original selectable. Upload is not the limit: ~260 Mbit/s measured through the tunnel (cloudflared docker-compose notes, 2026-09-26).
- 2026-11-23: hostname `music.holy-grail.ch`; Cloudflare route added by the owner the same day.
- 2026-11-23: admin = owner's admin account, created locally before any SSO login (first SSO user would become admin otherwise); no rate limit on the route (as Jellyfin).

- 2026-11-24: owner rejects Authentik app passwords as a second credential: no Subsonic phone apps. Phone uses the Navidrome web UI in the browser (SSO + MFA): tested by the owner, playback continues with the screen locked.
- 2026-11-24: Navidrome's web UI looks bad to the owner → next: Feishin as a second web UI behind the same login (own spec).
- 2026-11-25: no wiki page or What's new entry for music yet (owner). Write them, visible to `music-users`, once the real library is in.

## Findings (analysis 2026-11-23)
| Topic | Finding |
|---|---|
| fastpi capacity | Pi 5, 4 cores, 97 % CPU idle; RAM 7.9 GB, 1.8 GB available, 3 GB in swap; 66 containers |
| Disk space | NVMe 225 GB free; HDD `/mnt/seagate-black` 1.4 TB free |
| Navidrome RAM | No official figure, "very low"; peaks at first scan and concurrent transcodes (one ffmpeg each) |
| SSO, apps | Subsonic apps can't do OIDC; only path: Authentik proxy accepts Basic auth with an app password on `/rest` and passes the user header |
| Security | Navidrome keeps its own login when proxy auth is on: port only via Traefik, header trusted only from Traefik |
| Rejected | Bypass Authentik on `/rest` + Navidrome passwords: second credential |
| Revocation (measured) | group removed or app password deleted → access ends within ≤ 61 s |
| Load (measured) | 6 parallel Opus 192 transcodes, run flat out: Navidrome RAM peak 122 MiB of 768, CPU capped at 2 cores; host RAM still 1.8 GB available; idle 50 MiB RAM |
| Fallback | Jellyfin on beefy (OIDC plugin, Quick Connect), sleeps ~45 s wake |

## Sources
- https://navidrome.org/docs/usage/reverse-proxy
- https://navidrome.org/docs/usage/integration/authentication/
- https://navidrome.org/docs/usage/security
- https://support.symfonium.app/t/certain-subsonic-api-calls-are-missing-authorization-headers/12803
