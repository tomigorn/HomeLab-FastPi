# Navidrome

Music server (Subsonic API, Jellyfin API for Finamp), PoC. `https://music.holy-grail.ch`, login only via Holy Grail (Authentik), group `music-users`. Second web UI: Feishin at `/feishin/` (`Docker/Feishin`).

```
Cloudflare Tunnel → Traefik (authentik@file) → navidrome:4533
Cloudflare Tunnel → Traefik /jellyfin (no forward auth, Quick Connect only) → navidrome:4533
LAN/VPN: AdGuard *.holy-grail.ch rewrite → Traefik
```

| What | Where |
|---|---|
| Music (HDD, read-only) | `/mnt/seagate-black/library/music` → `/music` |
| DB, cache (NVMe) | `./data` (uid 65062) |
| Settings | `.env` (env vars `ND_*`) |
| Route | `Traefik/traefik/dynamic/music.yml` |
| SSO app "Music" | `Authentik/scripts/provision-music-sso.py` |
| Checks | `_global/post-update.d/Navidrome.sh` |

## Login
- Browser: Holy Grail login; the Navidrome user is created from the Authentik username on the first visit.
- Navidrome trusts `X-authentik-username` only from Traefik (`10.24.33.3` on `traefik_navidrome`); any other source gets the normal Navidrome login, which no one has a password for.
- Admin: the owner's admin account, created locally before the first SSO login (otherwise the first SSO user becomes admin); its local password is random and discarded.

## Phone: Finamp
Finamp (Android, iOS) talks to Navidrome's Jellyfin API at `/jellyfin`. That route has no Holy Grail gate (an app can't pass it); the only way in is Quick Connect, approved in the browser behind the Holy Grail login. Spec: `docs/specs/navidrome-finamp.md`.

1. Install Finamp (Play Store, App Store or F-Droid).
2. Server: `https://music.holy-grail.ch/jellyfin`
3. Choose Quick Connect; the app shows a 6-digit code (valid 10 min, one use).
4. Browser: `https://music.holy-grail.ch/` (Holy Grail login) → user menu top right → Quick Connect → enter the code, check app and device name, approve.
5. Downloads: album → download; original file or a smaller transcode (Opus), playable offline.

| Rule on `/jellyfin` | Where |
|---|---|
| Password login (`Users/AuthenticateByName`) → 403 for everyone | `music.yml` `music-jellyfin-password-block` |
| `X-authentik-*` headers blanked (Navidrome trusts `X-authentik-username` from Traefik) | `music-jellyfin-no-user-header` |
| Quick Connect start/redeem: 10/min, burst 5 per client | `music-jellyfin-quickconnect` |
| Server name `Holy Grail Music` (no version for anonymous callers) | `.env` |

### Revoking a phone
Jellyfin tokens never expire, and removing someone from `music-users` does not end them (measured 2026-11-30). To cut a user off, do both:
1. Authentik: remove from `music-users` (no new Holy Grail logins).
2. Change their Navidrome password, which ends every Jellyfin token of that user (measured: old token → 401). Admin web UI: Users → user → password; or on fastpi: `docker exec -it navidrome navidrome user edit -u <user> --set-password` (a random value; nobody needs it, login is SSO).

Deleting the player under Settings → Players does not revoke the token (tokens are checked against the user, not the player).

### Browser
| Web UI | URL |
|---|---|
| Navidrome | `https://music.holy-grail.ch/` |
| Feishin (nicer player, `Docker/Feishin`) | `https://music.holy-grail.ch/feishin/` (first time: Holy Grail username + any text as password) |

Phone browser → "Add to home screen" for an app icon; playback goes on with the screen locked. Subsonic apps (Symfonium, Amperfy, …) can't log in: no app passwords, `/rest` without a Holy Grail session gets the login redirect. Removing a user from `music-users` stops new logins at once; a session already open keeps working until it expires (up to 1 h, `music-proxy` in Authentik; re-login is silent while the Holy Grail login lives).

## Operate
| Task | Command (fastpi, `~/Projects/Docker`) |
|---|---|
| Start / apply `.env` | `docker compose --project-directory Navidrome up -d` |
| Checks | `_global/scripts/post-update-check.sh Navidrome` |
| Give a user access | Authentik: add to group `music-users` |
| Rescan | nightly 23:30 full scan; the file watcher picks up new files |
| Quick Connect end to end (canary, public path) | `Navidrome/scripts/quickconnect-e2e.sh` (one canary login; strips the canary afterwards) |

## Update and rollback
Back up before every image bump; a new version may migrate the DB one way.

| Step | Command (fastpi, `~/Projects/Docker`) |
|---|---|
| Backup | `docker compose --project-directory Navidrome stop navidrome && sudo cp -a Navidrome/data Navidrome/backups/<date>-pre-<version>/data && docker compose --project-directory Navidrome start navidrome` |
| Update | edit the tag in `docker-compose.yaml`, `docker compose --project-directory Navidrome up -d`, `_global/scripts/post-update-check.sh Navidrome` |
| Rollback | `docker compose --project-directory Navidrome stop navidrome && sudo rsync -a --delete Navidrome/backups/<date>-pre-<version>/data/ Navidrome/data/`, old tag back in `docker-compose.yaml`, `docker compose --project-directory Navidrome up -d` |

Backups live in `backups/` (gitignored). 2026-11-30: `backups/2026-11-30-pre-0.65.0/` (data of 0.64.2, restore tested, plus `music.yml` before the `/jellyfin` route).

Test material: four public-domain albums (FLAC and MP3), source and licence per album in `music/SOURCES.md`.
