# Navidrome: Finamp with Quick Connect

Status: 🔨 built and verified 2026-11-30 (script run through the public path, all ✅); open: ✋ owner test on a real phone.
Folder: `~/Projects/Docker/Navidrome/`, route `Docker/Traefik/traefik/dynamic/music.yml`. Part of the [Navidrome PoC](navidrome-poc.md).

## Goal
A phone app with offline downloads and no password: Finamp signs in with Quick Connect against Navidrome's Jellyfin API at `https://music.holy-grail.ch/jellyfin`; the user approves the code in the Navidrome web UI behind the Holy Grail login.

## Done-list
| # | Item | Verified by |
|---|---|---|
| ✅ 1 | Navidrome 0.64.2 → 0.65.0; DB backup and a tested restore first; rollback written down (backup + old image) | backup listing; restore copy started on 0.64.2 and read; image tag |
| ✅ 2 | Jellyfin API on (`ND_JELLYFIN_ENABLED=true`), Quick Connect on (default) | `GET /jellyfin/System/Info/Public` through the public path |
| ✅ 3 | Route `/jellyfin` without forward auth, priority above `music`; it blanks `X-authentik-username` (and the other `X-authentik-*` headers) | forged header on `/jellyfin/Users/Me` → 401; forged header elsewhere → login redirect |
| ✅ 4 | Password login (`Users/AuthenticateByName`, any case, extra slashes) refused at Traefik | `POST` → 403 |
| ✅ 5 | Rate limit on the Quick Connect routes; `music-secure-headers` on every `/jellyfin` router | burst of `Initiate` → 429; `X-Robots-Tag` on the answer (Cloudflare rewrites HSTS) |
| ✅ 6 | Quick Connect end to end: canary in `music-users`, code started, approved in the web UI behind a real Holy Grail login, token works; without approval → no token | scripted run `scripts/quickconnect-e2e.py` |
| ✅ 7 | Revocation: canary out of `music-users` → measured result; how to revoke in the README | same script, after the group change |
| ✅ 8 | 2–3 public-domain albums (FLAC and MP3, cover art, ≤ ~1 GB disk space on the HDD), `SOURCES.md` per album; scanned, visible via the Jellyfin API | `GET /jellyfin/Items?IncludeItemTypes=MusicAlbum` |
| ✅ 9 | Downloads through the public path: one original (checksum = file on disk), one Opus transcode (valid Opus, length plausible) | same script |
| ✅ 10 | Docs: README "Phone: Finamp", CUSTOMIZATIONS, post-update check (Quick Connect + forged header + password block), smoke test, roadmap | files; `post-update-check.sh Navidrome`, `smoke-test.sh` |
| ✋ 11 | Owner: install Finamp, sign in with Quick Connect, download an album, play it in flight mode | owner |

## Findings (measured 2026-11-30, public path)
| Topic | Result |
|---|---|
| Upgrade | backup of `data/` (container stopped), restore copy started on 0.64.2 in a throwaway container and read (albums, users); 0.65.0 migrated the DB in < 1 s |
| Security | `AuthenticateByName` 403 (3 spellings); forged `X-authentik-username` on `/jellyfin/Users/Me` → 401, elsewhere → login redirect; `/jellyfin/../api` → login redirect; `/JELLYFIN/…` → login redirect; 8× `Initiate` → 5× 200, then 429 |
| Quick Connect | code issued; before approval `Authenticated=false` and redeem → 404; web UI approval (`/api/quickconnect/authorize`) → 200; token → `Users/Me` = canary; second redeem → 404 |
| Library | 3 new albums visible via `/jellyfin/Items` with cover art |
| Downloads | original FLAC 39,692,398 bytes, sha256 = file on disk, `Content-Length` matches; Opus via `Audio/{id}/universal` 3,974,886 bytes, codec opus, 229.2 s of 229.2 s |
| Revocation | canary out of `music-users`: Jellyfin token still 200 after 135 s (tokens never expire); `navidrome user edit --set-password` → old token 401. Details: private batch report 2026-11-30 |
| Defence in depth | Navidrome's Jellyfin API reads only its own token, not the user header (source `server/jellyfin/middlewares.go`); the header blanking is the second layer |

## Untouched
Authentik flows, stages, policies; other Traefik routes; Traefik/Authentik/CrowdSec/AdGuard restarts; Cloudflare.

## Decisions
- 2026-11-30 (owner): `/jellyfin` public via the tunnel (Cloudflare terms risk on audio accepted for now).
- 2026-11-30 (owner): the 0.65 DB migration may run unattended (PoC test data only); backup + tested restore first, rollback = backup + old image.
- 2026-11-30 (owner): the `music.yml` change may go live unattended (live reload, backup, one-command rollback). Music is a closed beta for the owner alone.
- 2026-11-30 (owner): phone app = Finamp with Quick Connect against Navidrome (answers the roadmap question "Music on phones").
- 2026-11-30: revocation = remove from `music-users` and change the Navidrome password (README "Revoking a phone"); group removal alone does not end a Jellyfin token.
- 2026-11-30 (owner, D5): music web session 1 h instead of 24 h (`music-proxy` in Authentik), so a person removed from `music-users` can approve new Quick Connect codes for at most 1 h; live 2026-11-30 22:09, sessions opened before keep their 24 h once.
- 2026-11-30: test covers are self-made; archive.org albums carry the Public Domain Mark 1.0 (`music/SOURCES.md`).

## Rollback
- Navidrome: README "Update and rollback" with `backups/2026-11-30-pre-0.65.0/`.
- Route: `cp ~/Projects/Docker/Navidrome/backups/2026-11-30-pre-0.65.0/music.yml ~/Projects/Docker/Traefik/traefik/dynamic/music.yml` (live reload).

## Sources
- https://www.navidrome.org/docs/usage/features/jellyfin/
- https://github.com/navidrome/navidrome/blob/v0.65.0/server/jellyfin/README.md
- https://github.com/navidrome/navidrome/releases/tag/v0.65.0
