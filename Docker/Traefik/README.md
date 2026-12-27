Create the shared proxy network before starting any services.
The subnet must be pinned so the gateway IP (`172.24.0.1`) is always
predictable — the Traefik dashboard allowlist depends on it.

```bash
docker network create --subnet 172.24.0.0/16 traefik_proxy
```

Also by hand (Traefik and the mouse stack both join it as external):

```bash
docker network create --internal --subnet 10.24.25.0/28 traefik_mouse
```

## Secrets

Files in `traefik/secrets/` (gitignored, mounted at `/secrets`), never env values:

| File | Read by |
|---|---|
| `cf_dns_api_token` (65026, `0400`) | lego `CF_DNS_API_TOKEN_FILE` (Cloudflare DNS challenge) |
| `crowdsec_lapi_key` (pi:65026, `0640`) | `dynamic/crowdsec.yml` `crowdsecLapiKeyFile` |

## Entrypoints

| Name | Port | Who reaches it | Purpose |
|------|------|----------------|---------|
| `web` | 80 | public | HTTP→HTTPS redirect + ACME HTTP challenge |
| `websecure` | 443 | public (Cloudflare tunnel) | every `holy-grail.ch` service |
| `internal` | 8080 (not published) | Prometheus over `traefik_metrics`; the `activity` container (172.24.255.10 only, `activity-internal.yml`) | `/metrics`; `/activity/{waker,gate,qbit}/` internal routes (`../Activity/README.md`) |
| `langtool` | 8443 | public (direct forward, router WAN 443 → 8443) | the two ddns services below, `ai`/`sso.holy-grail.ch` direct (no Cloudflare), the apex `holy-grail.ch` (HSTS preload) |

## Certificates

| Resolver | Storage | Challenge | Hosts |
|---|---|---|---|
| `cloudflare` | `letsencrypt/acme-dns.json` | DNS (Cloudflare) | every `holy-grail.ch` router |
| `le` | `letsencrypt/acme-http.json` | HTTP on `web` (port 80) | the two ddns hosts |

Both use `keyType: EC256` since 2026-12-01 (TLS handshake ~45 → ~22 ms on the LAN; RSA-4096 before). A changed `keyType` only applies to new certificates: to reissue, stop Traefik, remove the entries from the storage file, start it (DNS certs come back in parallel in ~30 s, default cert meanwhile). Backup of the RSA state: `~/backups/traefik-acme/2026-12-01-pre-ec256/`.

## TLS options (2026-12-22)

Spec: `docs/specs/archive/edge-tls-tunnel-sni.md`. `dynamic/tls.yml` = `tls.options.default`, for every router without its own options (hot reload).

| Setting | Value |
|---|---|
| Versions | TLS 1.2 + 1.3 |
| TLS 1.2 ciphers | ECDHE-ECDSA with AES-GCM or CHACHA20 only (certs are EC256), same set as `direct-modern` |
| `sniStrict` | on: a handshake without a known name is refused (no "TRAEFIK DEFAULT CERT") |
| `lan-selfsigned` | only `beefy-wol`, `tower-wol` and `ai-server-wol.fastpi.homelab`: TLS 1.3, self-signed default cert, no `sniStrict` (no public cert for `.homelab`); check `traefik.lan-wake-pages` |
| Check | smoke test `tls :443 …`, `tls :8443 …` |
| Rollback | `rm traefik/dynamic/tls.yml` (back in seconds) |

The tunnel sends the name: every Cloudflare route has Origin Server Name = its hostname, certificate verification on (`../cloudflared/README.md`). A script that calls Traefik by IP must send the name (`curl --resolve <host>:443:<ip>`), never `Host:` alone. The log warns that TLS 1.2 key exchange is not post-quantum: expected, TLS 1.3 clients use X25519MLKEM768.

Encoded path characters (`encodedCharacters`, 400): `websecure` refuses `%2F` `%5C` `%00` (`%25 %3B %3F %23` stay allowed, they occur in file names); `langtool` refuses all seven. Check: `traefik.encoded-chars`.

`requests.holy-grail.ch` enforces a `Content-Security-Policy` (`dynamic/requests.yml`, verified 2026-10-31 with a logged-in canary in `streaming-requesters` over discover, movie, TV, requests, search, profile). Only violation: Zod 4's `Function("")` probe (`unsafe-eval`, try/catch, falls back to non-JIT parsing), so `'unsafe-eval'` stays out. Re-test: add the canary with `Authentik/scripts/canary-groups.sh add streaming-requesters`, enable it, run a Playwright probe, then `remove` + `canary-disable.sh`. Download-now: with manage-requests the `/_download-now/api` call returned 200 and `download-now.js` ran with no extra violation, but the button only shows for a title with a running search or download, and pressing it changes real Radarr/Sonarr state, so the button itself was not pressed. `img-src` includes `https://sso.holy-grail.ch/avatar-img/`: avatars chosen in the avatar picker load from there (missing it broke those profile pictures, fixed 2026-10-31; the canary has no picker avatar, so the probe missed it). Next.js 16.4's Turbopack inline bootstrap does not need a hash or `'unsafe-inline'`: Seerr's own image serves it as `/hg-turbopack-bootstrap.js` (HomeLab-BeefyServer `Seerr/image/patches/`, 2026-11-02).

`requests.holy-grail.ch` static files skip forward auth (router `requests-static`, priority 5, since 2026-11-15, for speed): `/_next/static/…`, `/_indexer-bar/<name>.js|css`, the favicons and `site.webmanifest`. They are public code; no `requests-wake` on them (anonymous hits never boot beefy, 502 while it sleeps). Pages, `/api`, `/_indexer-bar` data (`*.json`) and `/_next/image` stay behind Authentik. Check `traefik.requests-static-open`.

| Service | Host | Entrypoint | Login |
|---|---|---|---|
| LanguageTool | home DDNS name (`DDNS/.env` `HOME_DDNS`) | `langtool` | per-person token URL |
| WG-Chores (old v1 URL) | `wg-aemtli.ddns.net` (`dynamic/wg-chores.yml`) | `langtool` | permanent redirect to `wg-chores.holy-grail.ch` (v2) since 2026-11-15; v1 containers stopped, data kept |
| AI chat (direct) | `ai.holy-grail.ch` (`dynamic/ai-direct.yml`) | `langtool` | Authentik forward auth (`ai-users`), then the wake gate `ai-wake` (AI-Server-Waker `:9003`; not on `/ai-status`), see below |
| SSO login (direct) | `sso.holy-grail.ch` (`dynamic/sso-direct.yml`; LAN/VPN: `sso.yml` on `websecure`) | `langtool` | Authentik for every app; AppSec WAF, open worldwide (impossible-travel check in Authentik), see below |
| AI coding API | `ai-api.holy-grail.ch` (`dynamic/ai-api.yml`, name only in AdGuard) | `websecure`, `local-networks` | llama bearer key |

ai-server backends (`ai`, `ai-llama`) use TLS only: transport `ai-server-tls` in `ai-api.yml` (our CA pinned, `serverName: ai-server.lan`, client cert CN=traefik from `traefik/secrets/ai-tls/`); details and rotation: HomeLab-AI-Server README "Backend TLS". Egress `docker-user-lan-guard.sh`: Traefik → ai-server only `:3443`, `:8443`.

No-IP stays for the home DDNS name and `wg-aemtli.ddns.net` (owner 2026-11-01: URLs can't change); needs the 30-day No-IP confirmation ("Confirmed today" on due-dates.holy-grail.ch, Telegram reminder).

## AI without Cloudflare (2026-12-14)

Spec: `docs/specs/ai-direct-https.md`. Internet → router WAN 443 → `:8443` (`langtool`), TLS ends here; `ai.yml` stays the `websecure` route (LAN/VPN through AdGuard, the tunnel until the DNS switch).

| Hardening | Where |
|---|---|
| TLS 1.2+ (1.3 preferred, X25519MLKEM768 first), TLS 1.2 only ECDHE-ECDSA AEAD | `tls.options.direct-modern` (dynamic) |
| Client IP = TCP peer: `!ClientIP(172.24.0.0/16)` in every rule, so docker-proxy/tunnel traffic (the only source whose `Cf-Connecting-Ip` is believed) never matches | `ai-direct.yml`, `sso-direct.yml` |
| CSP (`connect-src`/`img-src 'self'`: nothing loads from or sends to another site), HSTS, `no-referrer`, COOP, Permissions-Policy, `noindex`; set before forward auth, so the login redirect has them too | `ai-direct-headers` |
| Rate limit 50/s, burst 150 (busiest real second 49); build files (`/_app/immutable/`, `/static/`) exempt, still behind the login | `ai-direct-rate-limit` |
| Upload cap 100 MiB, only on `POST /api/v1/files/` (buffering would hold streamed answers) | `ai-direct-upload-limit` |
| CrowdSec + real-ip | `langtool` entrypoint (as `websecure`) |

`encodedCharacters` on `langtool` refuses all seven: 0 of 12'522 `ai` requests in 14 days had one in the path (query strings are not checked). `sniStrict` is set in the shared `default` TLS options (`dynamic/tls.yml`, section TLS options).

DNS: `scripts/ai-direct-dns.sh` (backup/apply/rollback). Checks: smoke test "Direct path", Prometheus job `blackbox-direct` (`DirectPathDown`). The AI logs in on `sso` (embedded outpost) since 2026-12-14; the AI's own outpost and `auth.holy-grail.ch` are retired (git history: `auth-direct.yml`, `scripts/ai-direct-auth-switch.sh`).

## SSO without Cloudflare (2026-12-14)

Spec: `docs/specs/sso-direct.md`. `sso.holy-grail.ch` is DNS only (CNAME to the home DDNS name): every login reaches Traefik `:8443` directly; the apps keep their own path (tunnel or direct). LAN/VPN: AdGuard → `websecure` (`sso.yml`), unchanged.

| Hardening | Where |
|---|---|
| Routers mirror `sso.yml`: admin UI/API LAN/VPN only (403 here), open-redirect guard, `/static/` without rate limit | `sso-direct.yml` |
| `!ClientIP(172.24.0.0/16)`, TLS `direct-modern`, HSTS preload headers, `default-rate-limit` | `sso-direct.yml` |
| CrowdSec AppSec (WAF: virtual patches + generic rules); no country filter since 2026-12-14 (Authentik README "Impossible travel") | middleware `crowdsec-appsec@file` (`crowdsec.yml`), config `appsec-default` (`../CrowdSec/config/acquis.yaml`) |
| Fails open like the bouncer: AppSec down = requests pass, IP bans still apply | `crowdsecAppsecUnreachableBlock/FailureBlock: false` |
| IP reputation, community blocklist, Authentik lockout after failed logins | `langtool` entrypoint, CrowdSec, Authentik |

Not replaced: Cloudflare's volumetric DDoS absorption. `/static/` skips AppSec (public build files). The home IP is in CrowdSec's `home` allowlist, which AppSec honours: test the WAF from outside (`gluetun_mouse`) or with `../CrowdSec/tests/test_appsec.sh`. DNS: `scripts/sso-direct-dns.sh backup|apply|rollback|delete-auth|status`.

## HSTS preload (2026-12-14)

`holy-grail.ch` was submitted to the browsers' HSTS preload list (hstspreload.org, status `pending` → shipped with a later Chrome/Firefox/Safari release). Browsers then use HTTPS for the apex and **every** `*.holy-grail.ch` name, also on the first visit; `http://` and invalid certificates can no longer be clicked through.

| Piece | Where |
|---|---|
| Zone HSTS on proxied names: 12 months, includeSubDomains, preload, No-Sniff on (since 2026-12-22, before 6 months without preload); forward-auth 302 redirects carry no HSTS (neither Traefik nor Cloudflare adds it) | Cloudflare dashboard, SSL/TLS → Edge Certificates |
| Apex DNS: CNAME `holy-grail.ch` → home DDNS name, DNS-only (proxied, Cloudflare would replace the header with its zone HSTS: 6 months, no `preload`) | Cloudflare DNS |
| Apex route: header `max-age=31536000; includeSubDomains; preload`, 307 (temporary) → `sso.holy-grail.ch`; `http://` → 301 to `https://holy-grail.ch` (`web` entrypoint) | `dynamic/apex.yml` (`langtool` + `websecure`) |
| Check | post-update `traefik.apex-hsts-preload`; `curl -s "https://hstspreload.org/api/v2/status?domain=holy-grail.ch"` |

Rules while listed:
- Every name under `holy-grail.ch` needs a valid certificate on HTTPS; no LAN UI via `http://name.holy-grail.ch[:port]` (use `fastpi.homelab` names for plain HTTP).
- Keep `apex.yml` and the apex record: the list is re-scanned, an apex without the header can be dropped.

Removal (months, affects all subdomains): first replace the header in `apex.yml` with `stsSeconds: 0` (no `preload`), then request removal at https://hstspreload.org/removal/ ; browsers drop it with a release after the list update.

## Networks (H-2, 2026-10-25)

Public apps and crown jewels have their own network, shared only with Traefik (`traefik_<app>`, defined in `docker-compose.yaml`, Traefik `.3` on each). Traefik's default route and published ports stay on `traefik_proxy` (`gw_priority`, 172.24.255.3). Pinned: Authentik trusts `10.24.15.3`, Portainer `10.24.7.7`, VPN NAT `10.24.5.5`. Full list: `../_global/docs/container-hardening.md`. `traefik_mouse` (10.24.25.0/28, gluetun_mouse `.2`, ABR `.4`, importer `.5`, books-proxy `.6`) is created by hand, not by this compose. Other apps are still on `traefik_proxy`.

`langtool` exists so the external `:443` forward can point at it instead of the
shared `websecure` entrypoint. The home DDNS name (LanguageTool) is a direct-ingress service
(not behind Cloudflare), so forwarding external `443 → 192.168.1.2:443` let
anyone hit the home IP with a spoofed `Host:` and reach every `holy-grail.ch`
service, bypassing Cloudflare and exposing the origin. On `:8443` only the
LanguageTool and WG-Chores routers are bound, so a spoofed host there returns 404.

**Router change the owner must make (Zyxel), to close the bypass:**
1. Open the Zyxel admin page, go to the NAT / Port-Forward (virtual-server) list.
2. Find the existing rule forwarding external TCP **443** to **192.168.1.2 : 443**.
3. Change its internal port from **443** to **8443** (internal host stays
   `192.168.1.2`). Leave the external port **443**.
4. Save/apply.

During the transition the LanguageTool routers are bound to **both** `websecure`
and `langtool`, so access keeps working before and after the router change.
Once the router points `443 → :8443`, remove `websecure` from the LanguageTool
routers (the gitignored `dynamic/languagetool.yml` and `languagetool-token.yml`; templates in `dynamic-example/`)
and `docker compose up -d` Traefik — that is the step that finally closes the
`:443` bypass.

## Routes to beefy

Forward auth first (`authentik@file`), then the wake gate `http://192.168.1.2:9001/gate?port=<backend port>`, so only a signed-in user wakes beefy (exception: Jellyfin apps, see `jellyfin.yml`). Traefik (`172.24.255.3`) may reach every beefy port (`_global/scripts/docker-user-lan-guard.sh`).

| Host | Backend | Reach | Group |
|---|---|---|---|
| `jellyfin`, `requests`, `tracker` | `:8096`, `:5055`, `:8012` | public | streaming groups (Authentik README) |
| `radarr`, `sonarr`, `prowlarr`, `bazarr`, `qbittorrent`, `sabnzbd` | `:7878`, `:8989`, `:9696`, `:6767`, `:8080`, `:8081` | LAN + VPN | `streaming-admins` |
| `vpn-status-beefy` | `:8087` | LAN + VPN | `homelab-admins` |
| `dt` (Dependency-Track, `dt.yml`) | `:8090` | public | `homelab-admins`, then DT's own Holy Grail login |
| `jellyfin` `/hss-popular/` (`jellyfin-popular.yml`) | `:8097` "Currently popular" request backend | public | no forward auth: the backend checks the user's own Jellyfin token with Jellyfin (beefy `Docker/Jellyfin/README.md`) |
| `report` (`report.yml`) | `:8098` problem reports (download-now) | public | `streaming-users`, `streaming-admins`; `report-secret@file` (gitignored, template `dynamic-example/report-secret.yml`) adds `X-Report-Secret`: the backend trusts the Authentik headers only with it (beefy Seerr README "Problem reports") |

`tracker.yml` (Floppy) is an allow-list, not a catch-all:

| Router | Matches | Result |
|---|---|---|
| `tracker` | `/` + the first path segments of Floppy's web UI | forward auth, wake, CSP + security headers, 64 MB body limit |
| `tracker-search` | `/search…` | same, plus 3 req/s per client (burst 30) |
| `tracker-token-urls` | `/webhook/`, `/calendar/download/`, `/stremio-addon/`, `/apis/`, `/rss/`, `/api/` (except `/api/cache-status/`) | 403, **not in the access log** (token in the URL) |
| `tracker-blocked` | methods other than GET/HEAD/POST/DELETE, shared metadata edits, TMDB proxy, comics, server-URL integrations, password login | 403 |
| none | everything else (health, OAuth device server, `/admin`, new upstream paths) | 404 |

Why per path, and the check after a Floppy update: HomeLab-Beefy `Docker/Floppy/README.md` "Security".

## Routes to the mouse stack (fastpi audiobooks)

Over `traefik_mouse` to `gluetun_mouse` (`10.24.25.2`). LAN + VPN only (`local-networks@file`, no public DNS), then `authentik@file`; the apps trust only Traefik's `10.24.25.3`.

| Host | Backend | Group | App login |
|---|---|---|---|
| `qbittorrent-audiobooks` | `:8080` qbittorrent_mouse | `streaming-admins` | bypassed for `10.24.25.3/32`, Referer stripped |
| `sabnzbd-audiobooks` | `:8081` sabnzbd | `streaming-admins` | none; `local_ranges` + `host_whitelist` in `sabnzbd.ini` |
| `vpn-status-mouse` | `port-updater:8087` | `homelab-admins` | Basic, injected by Authentik |
| `prowlarr-audiobooks` | `:9697` prowlarr-gate → prowlarr_mouse | `streaming-admins` | External (Holy Grail only); the gate lets only Traefik into the UI |
| `books` | books-proxy `10.24.25.6:8080` → ABR (Docker/Audiobook-Requests) | `streaming-requesters` | **public** (Cloudflare tunnel, like `requests`; no `local-networks@file`), ABR OIDC (`books-login`), trusts X-Forwarded-* from `10.24.25.3` only |

`traefik_mouse` members: gluetun_mouse `.2`, Traefik `.3`, audiobookrequest `.4`, audiobook-importer `.5`, books-proxy `.6` (ABR and the importer reach prowlarr-gate `:9697` with the API key and qBittorrent `:8080` here; the importer logs in to qBittorrent, only `.3` is bypassed).

## Compression and cache (2026-12-01)

Per router, file provider only (no restart). One shared middleware `compress-text@file` (`dynamic/defaults.yml`): zstd, br, gzip, bodies over 1 KB, only text types (html, css, js, json, svg, plain). An allowlist, so event streams, media and websocket upgrades pass untouched.

| Router | Compressed | Why / why not |
|---|---|---|
| `loyalty-cards`, `notes`, `wiki`, `tech-radar`, `server-specs`, `stonks` | yes | text assets, no Caddy/nginx `encode` on their side |
| `authentik`, `authentik-static` | no | Authentik already sends zstd/br itself (the flow HTML 37 KB stays plain, websockets/outposts on the same router) |
| Waker routes (beefy/tower), Jellyfin, audiobookshelf, `*arr`, music, requests | no | long-lived streams, range requests, websockets; not worth the risk |

`authentik-static-immutable` (priority 60): `Cache-Control: public, max-age=31536000, immutable` only for versioned build files (`/static/dist/chunks/*` content-hashed, `/static/dist/*-<version>.js|css`). `assets/images/*` is unversioned and keeps the default.

Check: `curl -s -o /dev/null -w '%{size_download}\n' -H 'Accept-Encoding: zstd' https://loyalty-cards.holy-grail.ch/assets/<index-*.js>` (about 330 KB transfer instead of 1.1 MB). New text app router: add `- compress-text@file` to its middlewares.

## Client IPs

Every backend, `crowdsec@file` and `default-rate-limit` see **one** address in `X-Forwarded-For`: the real client. Set by `real-ip@file` (own local plugin `traefik/plugins-local/src/github.com/tomigorn/realip`, stdlib only, no download), first middleware on `websecure`, `langtool`, `internal`.

| Request arrives from | Client IP used |
|---|---|
| `172.24.0.1` (Cloudflare tunnel; also host/container hairpins) | `Cf-Connecting-Ip` (Cloudflare always overwrites it) |
| anything else (LAN, VPN `10.24.5.5`) | connection address |

Connection address Traefik sees, measured 2026-10-24 (`userland-proxy: true`, the default; `false` was tried and reverted because host requests then arrived as `172.24.0.1` and LAN-only routes returned 403 from the host):

| Source | Arrives as |
|---|---|
| cloudflared (`infra__cloudflare_default`, tunnel ingress `https://192.168.1.2:443`) | `172.24.0.1` |
| host processes and host-network containers (`curl https://192.168.1.2`) | `192.168.1.2` |
| containers whose default route is another network (authentik-server, prometheus) | `172.24.0.1` |
| containers whose default route is `traefik_proxy` (claude-mockups) | their own `172.24.x.y` |
| LAN clients | their LAN IP |
| VPN clients (wg-easy DNAT to `10.24.5.3` on `traefik_wg`) | `10.24.5.5` |

| Consumer | How it picks the IP |
|---|---|
| Authentik | leftmost XFF, trusts only `10.24.15.3` (Traefik on `traefik_authentik`, see [Authentik README](../Authentik/README.md#client-ip-audit-log-reputation-policy)) |
| `default-rate-limit` | `sourceCriterion.ipStrategy.depth: 1` (+ `ipv6Subnet: 64`) = one bucket per client; before 2026-10-24 the whole internet shared the `172.24.0.1` bucket |
| `crowdsec@file` | rightmost XFF from `172.24.0.1` = the same IP |
| `local-networks@file` | connection address only, headers never count. A new route with it also goes into the VPN tile list (`LOCAL_ONLY`), else `authentik.vpn-tiles-hosts` alerts: [Authentik README](../Authentik/README.md#vpn-hint-on-the-app-page) |
| access log | raw incoming chain (`spoofed, real`); the rightmost entry is the real one |

Why a plugin: Traefik cannot rewrite `X-Forwarded-For` itself, and `forwardedHeaders.trustedIPs` keeps the client-supplied left part. Test (spoof must not show up): `curl -s --resolve sso.holy-grail.ch:443:$(dig +short @1.1.1.1 sso.holy-grail.ch | head -1) -H 'X-Forwarded-For: 203.0.113.77' https://sso.holy-grail.ch/-/health/live/; docker logs --since 1m authentik-server | grep -o '"remote":"[^"]*"' | tail -1`

## Updating Traefik

Run before every Traefik bump (the image is pinned in `docker-compose.yaml`):

```bash
scripts/traefik-plugin-test.sh v3.8.0   # the NEW tag; exit 0 = safe to bump
```

Throwaway containers on their own network (no host ports, removed afterwards): the given Traefik tag with both local plugins (ro), the repo's `experimental` block + `websecure` middlewares + `real-ip.yml`/`crowdsec.yml` (IPs adapted), `traefik/whoami:v1.11.0` as echo, a mock CrowdSec LAPI (`caddy:2.11.7-alpine`) banning two TEST-NET IPs. The real CrowdSec is never touched.

| Check | Expected |
|---|---|
| log | `Plugins loaded` lists `realip` + `crowdsec-bouncer`, no error |
| Cf-Connecting-Ip from the gateway (v4 + v6) | backend sees that IP (spoofed XFF dropped) |
| request from another container | its own IP, Cf-Connecting-Ip ignored |
| banned IPv4/IPv6 | 403 (also proves the key file is read) |
| clean IPv4/IPv6 | 200 |

`_global/scripts/update-project.sh Traefik pull` runs it with the tag from the compose file and stops before changing anything if it fails. After the bump: `docker logs traefik`, `_global/scripts/smoke-test.sh` (it pins the expected version: update `traefik version` there).

## Access log rotation

`logrotate/traefik` rotates `traefik/logs/access.log` (daily or at 100 MB, 7 kept since 2026-12-16, compressed with `delaycompress` so CrowdSec can finish the old file). `postrotate` sends `USR1` to Traefik (`docker exec traefik kill -USR1 1`; `docker kill -s` would flag it as manually stopped, so it would not start at boot), which reopens and recreates the file (no restart); CrowdSec's file tail follows the new file.

| Task | Command |
|---|---|
| Install / update | `sudo install -m 0644 -o root -g root logrotate/traefik /etc/logrotate.d/traefik` |
| Dry run | `sudo logrotate -d /etc/logrotate.d/traefik` |
| Force one rotation | `sudo logrotate -f /etc/logrotate.d/traefik` |

Runs from the system `logrotate.timer`. The file is not created by logrotate (`nocreate`) because uid 65026 has no host user name; Traefik creates it itself.

## Access log masking (API keys, AI routers)

Privacy (review 2026-12-14 #9): lines of routers `ai@file` and `ai-*@file` lose their identifiers once CrowdSec has read them. Since 2026-12-27 API keys in URLs are masked on every router (Jellyfin apps put the user's token in `ApiKey=` of stream and download URLs). The whole access log is kept 7 days (`logrotate/traefik`, `rotate 7`).

| Masked | Becomes |
|---|---|
| every router: values of `ApiKey=`, `api_key=`, `X-Emby-Token=`, `X-MediaBrowser-Token=` (any case, path and referer) | `[key]` |
| AI routers: UUIDs anywhere in the line (chat, file, folder, user) | `[id]` |
| AI routers: `q=` values (search text) | `[removed]` (`q=` alone when `[removed]` is longer than the value) |
| AI routers: `id=` of `/api/v1/models/model/profile/image` | `[model]` |

| Part | Value |
|---|---|
| Tool | `log-mask/` (Rust) → `/usr/local/bin/traefik-log-mask` |
| Timer | `systemd/traefik-log-mask.{service,timer}`, every 5 min, root with only `CAP_DAC_OVERRIDE` (logs belong to uid 65026, no host user), no network |
| Live `access.log` | only lines that existed at the previous run (≥ 4 min ago; state `/var/lib/traefik-log-mask/state` = inode + size) |
| Rotated plain files | whole file once older than 4 min; `.gz`: `zcat f \| traefik-log-mask filter \| gzip` |

Why in place and same length: Traefik appends (`O_APPEND`) and CrowdSec tails by offset; a shorter file reads as truncated and CrowdSec would read it again from the start (old lines → bans). A masked line is padded with spaces to its old length, so the size never changes; no Traefik restart, no fifo.

```bash
docker build --target bin --output type=local,dest=log-mask/bin log-mask && sudo install -m 0755 log-mask/bin/traefik-log-mask /usr/local/bin/   # cargo test gates the build
sudo install -m 0644 systemd/traefik-log-mask.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now traefik-log-mask.timer
ln -s "$PWD/completions/traefik-log-mask.fish" ~/.config/fish/completions/   # tab completion
journalctl -u traefik-log-mask -n 5   # "masked N lines"
```

## Authentik SSO integration

[Authentik](../Authentik/README.md) is the homelab IdP, reached at
`sso.holy-grail.ch`.

`dynamic/sso.yml` routes `sso.holy-grail.ch` (websecure) →
`authentik-server:9000` — the Authentik login UI and API, reached via
Cloudflare Tunnel (`192.168.1.2:443`, HTTPS, No-TLS-Verify) → Traefik → here.

This is a vanilla Authentik install (login + outbound email only). There is no
forward-auth middleware and no pre-provisioned OIDC wiring in Traefik; apps that
use Authentik are configured directly in the Authentik web UI.

### Unlink blocked
`dynamic/sso-unlink-block.yml`: every "unlink account" call answers 403, for admins too (an unlinked SSO-only user is locked out). Break-glass: a shell on the host. The apps hide their buttons with injected CSS (beefy repo, `Docker/CUSTOMIZATIONS.md`). Spec: `docs/specs/archive/sso-unlink-block.md`.

| App | Blocked call |
|---|---|
| Jellyfin, Jellyfin beta (OIDC plugin) | `DELETE /oidc/link`, `DELETE /oidc/admin/users/{id}/link` |
| Seerr (`requests`) | `DELETE /api/v1/user/{id}/settings/linked-accounts/*` |
| Audiobookshelf | `PATCH /api/users/{id}/openid-unlink` |
