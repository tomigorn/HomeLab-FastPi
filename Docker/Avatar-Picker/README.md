# Avatar Picker

Netflix-style profile pictures for every Authentik user: pick one from a fixed gallery
at `https://avatars.holy-grail.ch` (Holy Grail login). The choice lands in the user's
Authentik attribute `avatar` as `https://sso.holy-grail.ch/avatar-img/img/<id>.png` and
reaches Jellyfin, Seerr and Home Assistant right away, Nextcloud through the OIDC `picture` claim at login (see below).

The way home (owner 2026-12-29): **Go to my apps →** in the bar links `https://sso.holy-grail.ch/` (accent red once you have an avatar; without one it is grey, has no link and `aria-disabled`, so the avatar is mandatory on this page, owner 2026-12-29); after a pick a green box below the bar stays with the same button. Without an avatar (a new account lands here right after sign-up, Authentik README `enrollment-redirect-avatars.yaml`) a welcome box at the top says "🎉 Your account is almost ready – Last step: choose your avatar … After that you can use everything", no skip; the first pick confirms "You're all set! … your account is ready to use" (owner 2026-12-29). Phones: "My apps →" and an icon-only 🎲; without an avatar the sticky bar has two rows, with one three (owner 2026-12-29: accepted). Tests: `tests/test_static.py`.

## Who can see what

| URL | Who | How (Traefik, `Traefik/traefik/dynamic/avatar-picker.yml`) |
|---|---|---|
| `avatars.holy-grail.ch` | every Authentik user | `authentik@file` forward auth + shared-secret header to the container |
| `sso.holy-grail.ch/avatar-img/*` from LAN or VPN | no login | router `avatar-img-local`: `ClientIP()` in the rule + `local-networks@file`, sets `X-Avatar-Access: lan`. Jellyfin (beefy) and Nextcloud (tower) fetch the images this way |
| `sso.holy-grail.ch/avatar-img/*` from anywhere else, picked image | everyone (no login) | router `avatar-img-public` sets `X-Avatar-Access: gated` (overwrites the client's). An image someone holds (`attributes.avatar`) is public, so the login page can show the pending user's avatar. `Cache-Control: public, max-age=300` |
| same, any other image | logged-in Authentik users | the container asks Authentik's `/api/v3/core/users/me/` with only the `authentik_session` cookie (200 = session; no redirects followed). Else 403, also for unknown ids. `Cache-Control: private` |

Container rules: no or unknown `X-Avatar-Access` = gated (fail closed); the picker's secret header opens every image. Picked set = Authentik's user list, cached 30 s, refreshed at once after a pick; on an Authentik error the last known set. Positive session answers cached 60 s (cookie hash only). No listing, no endpoint that lists picks.

Cloudflare: the edge caches a picked image ≤ 5 min (unpicked → gone from the edge within 5 min); the zone's Browser Cache TTL raises the browser copy to 4 h. Check after a Traefik change (home IP is allowlisted in CrowdSec, so test both paths):

```bash
H=sso.holy-grail.ch; PUB=$(dig +short $H @1.1.1.1 | head -1); U=https://$H/avatar-img/img
curl -s -o /dev/null -w '%{http_code}\n' --resolve $H:443:$PUB $U/<picked>.png        # 200
curl -s -o /dev/null -w '%{http_code}\n' --resolve $H:443:$PUB $U/<unpicked>.png      # 403
curl -s -o /dev/null -w '%{http_code}\n' --resolve $H:443:192.168.1.2 $U/<unpicked>.png  # 200 (what beefy/tower do)
```

## How a pick reaches other apps

The pick is stored in Authentik (`attributes.avatar`, the source of truth). Each pick also lands in `data/queue.json` (per user: avatar + time, last pick wins; written by the container, gitignored) and `scripts/avatar-sync.py` pushes it to every app below. Each app is its own target with its own state in `/var/lib/avatar-sync/synced.json`: one app down never blocks the others, a failure stays pending and is retried. A pending pick wakes beefy (Waker `POST :9001/wake`, wait ≤ 3 min for Jellyfin `/jf/status`), at most 3 times per pick; tower is never woken, an inactive target (Nextcloud) is never pending. Mapping: Authentik username → app user. Images: only our local pack (picker URL or the PNG itself).

| App | Supported | How |
|---|---|---|
| Authentik | yes (source) | the picker writes `attributes.avatar`; tenant avatars `attributes.avatar,initials` |
| Jellyfin (beefy) | yes | `ssh -L` (beefy-direct) to `127.0.0.1:8096` (local port taken meanwhile: a new one, up to 5 tries; up only while ssh runs), user by name (case-insensitive), `POST /UserImage` with the PNG. Key `secrets/jellyfin_api_key` (Jellyfin API key `avatar-sync`). Also `picture` claim at login |
| Seerr (beefy) | yes | API cannot set an avatar: `scripts/seerr-avatar.py` over ssh on stdin, runs as Seerr's uid 65109. User = `linked_accounts` (provider `holy-grail`). Jellyfin-linked: new `avatarVersion` + empty cache (follows Jellyfin, runs after it). OIDC user: new URL if the old one is a picker URL |
| Home Assistant | yes | websocket `person/update` `picture` = picker URL. Person = id `slug(username)` (`jane-admin` → `jane_admin`) or name equal to the username. Token `secrets/ha_token` (600, long-lived token of `jane-admin`); no file = target inactive, active on the next run once it exists |
| Nextcloud (tower) | prepared, inactive | `ssh tower-direct` → `docker exec -u www-data nextcloud php` → `IAvatarManager` with the PNG on stdin; only while tower's waker says up. Active once `secrets/nextcloud_users.json` (`{"<username>": "<Nextcloud uid = Authentik user uuid>"}`) exists. Until then: `picture` claim at login |
| Audiobookshelf | no | no user pictures |
| AudioBookRequest | no | user model has no picture |
| Grafana | no | avatars are Gravatar only (external, by email) |
| Portainer CE | no | no user pictures |
| Dependency-Track | no | no user pictures |
| Floppy (tracker) | no | no user pictures |
| wg-easy | no | user table has no picture |

| Trigger | What |
|---|---|
| right after a pick (and at boot) | `avatar-sync.path` (queue changed) starts `avatar-sync.service` (user `pi`) |
| every 5 min, only while something is pending | exit 75 = pending: the service starts `avatar-sync.timer`; exit 0 (all applied) stops it. Nothing runs on a schedule when everything is in sync |
| after an error or timeout (also at boot) | `Restart=on-failure` with backoff 1, 2, 4 … 60 min, forever (`StartLimitIntervalSec=0`); the retry timer is left as it is |

No firewall change: only ssh, which HOST-OUT-GUARD already allows, and HA on `127.0.0.1:8123`. On container start, picks made before the queue existed are backfilled.

```bash
journalctl -u avatar-sync.service -n 20                # last pushes
sudo systemctl start avatar-sync.service               # push pending now
python3 scripts/avatar-sync.py --status                # in sync | pending n
python3 scripts/avatar-sync.py --reconcile             # repair: push every pick again (wakes beefy only for a pending pick)
python3 scripts/avatar-sync.py --check ha              # HA pictures vs picks: ok n/n
```

Install (once): `sudo install -d -o 65002 -g 65002 data && sudo cp systemd/avatar-sync* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable avatar-sync.service && sudo systemctl enable --now avatar-sync.path`. Jellyfin key: on beefy `POST /Auth/Keys?app=avatar-sync`, token into `secrets/jellyfin_api_key` (600). HA token: HA as `jane-admin` → Profile → Security → Long-lived access tokens → Create, into `secrets/ha_token` (600).

Nextcloud, once tower is cleared (provider `Nextcloud` sends `sub` = user uuid; `--mapping-uid=sub`):

```bash
cd ../Authentik && echo 'import json; from authentik.core.models import User; print(json.dumps({u.username: str(u.uuid) for u in User.objects.filter(is_active=True, type="internal")}))' | docker compose exec -T server ak shell 2>/dev/null | tail -1 > ../Avatar-Picker/secrets/nextcloud_users.json && chmod 600 ../Avatar-Picker/secrets/nextcloud_users.json
```

## Run

```bash
cd Docker/Avatar-Picker
docker compose up -d --build          # build on fastpi only (local avatar pack in app/img-local/); cargo test runs in the build
python3 scripts/provision-authentik.py  # application, provider, scope (idempotent)
```

| Code | |
|---|---|
| Server | Rust (`rust/`, hyper + rustls), one static binary in a `scratch` image (no shell, no Python), uid 65002, read-only, 32 MB limit. Same endpoints, headers, caches and `data/queue.json` format as the Python server |
| Connections | idle keep-alive closes after 10 s (header read timeout); after 120 s a connection takes no new request, finishes the one in flight, and is cut only 30 s later; blocking pool max 16 threads, `pids_limit: 64` |
| Authentik URL | `AUTHENTIK_URL` must be `https://`, the binary refuses to start otherwise; plain `http://` only with `AUTHENTIK_ALLOW_HTTP=1` (black-box suite, dev) |
| Legacy | Python server `app/*.py` + `Dockerfile.legacy` (until removed); its unit tests `tests/test_server.py`, `test_core.py`, `test_authentik_api.py`, `test_pickqueue.py` |
| Host scripts | stay Python: `scripts/avatar-sync.py`, `seerr-avatar.py`, `provision-authentik.py`, `build_thumbs.py` (build stage `thumbs`) |
| Checks | `docker exec avatar-picker /avatar-picker healthcheck \| version \| check local-pack\|favicon\|state [user]\|thumbs\|secret-required\|queue\|picked\|token` (post-update check, smoke test, token rotation; secrets stay inside) |
| Black-box suite | `tests/blackbox/run.sh old \| new <binary> \| image <image>`: 51 tests (HTTP + start-up) against a fake Authentik in a private network namespace |

Token rights (checked 2026-10-31): the service account is no superuser and in no group; its only rights are the role `avatar-picker` with `view_user` + `change_user` (`scripts/provision-authentik.py`). That is the minimum: Authentik RBAC has no per-field permission, so `change_user` covers every field of every user: name, mail, username, active, attributes and also membership in non-superuser groups (Authentik refuses superuser groups without `enable_group_superuser` and roles without `change_role`; password resets and impersonation are separate permissions). Narrower would need a per-user object permission for every new user, so the token stays inside the container and is rotated yearly.

Secrets in `secrets/` (gitignored): `authentik_token` (service account `avatar-picker`,
API token), `picker_secret` (the header Traefik adds), `jellyfin_api_key`, `ha_token`, `nextcloud_users.json` (host sync only, not mounted into the container). The Authentik token expires after 365 days; timer `avatar-token-rotate` (Tue 22:47) runs `scripts/rotate-secrets.sh token-auto`: 45 days before expiry it creates a new token, verifies it as the container and deletes the old one (old one back on failure); alerts in Grafana README "Authentik service tokens". By hand: `token-rotate`, and `scripts/rotate-secrets.sh header`; nothing is printed and nobody has to log in again. Install the timer: `sudo install -m 0644 systemd/avatar-token-rotate.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now avatar-token-rotate.timer`. Test: `tests/test_rotate_secrets.sh`. Gallery sources and licences:
`LICENSES.md`; the gallery is built by `scripts/build-gallery.py` (`--missing` renders only new images). Tab icon: `app/static/favicon.svg` (the SSO dashboard's Avatar Picker icon); `scripts/build-favicon.py` renders the PNGs.

**Gallery speed:** the page shows 160/320 px WebP thumbnails (`<picture>` + `srcset`, full PNG as fallback), built into the image by `scripts/build_thumbs.py` (Dockerfile stage `thumbs`, Pillow pinned by hash). URLs carry a content hash (`/thumb/<id>.<hash>.<w>.webp`), so they are cached `private, max-age=31536000, immutable`; same access rules as the full images. Page and `/api/state` are gzipped. Full PNGs and their URLs (Authentik, Jellyfin, Seerr, HA) are unchanged.

| | before (v1.12.0) | after |
|---|---|---|
| bytes, all 729 images | 158 MB | 8 MB |
| bytes, first screen | 28.5 MB | 1.2 MB |
| first screen, 20 Mbit/s | 3.6 s | 0.9 s |
| scroll whole page, 20 Mbit/s | 62 s | 8 s |

**Rebuild** (`avatar-picker:local`; build stages `python:3.13-alpine` for the thumbnails and `rust:1.91-alpine`, both pinned by digest, A-30; final image `scratch`): set a `FROM` digest to the current one (`docker buildx imagetools inspect <image>`, first `Digest:`), then `docker compose up -d --build`. Automatic: weekly `rebuild-local` (`Server/4-Security-Monitoring/auto-updates.md` "Local builds") moves the pins, rebuilds, runs the black-box suite on the new image and rolls back on failure; by hand: `python3 ../_global/scripts/rebuild_local.py Avatar-Picker`.
