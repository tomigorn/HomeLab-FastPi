# Edge TLS, tunnel SNI, wg-chores-demo network

Goal: Traefik accepts only modern TLS (S5), refuses handshakes without SNI, and the Cloudflare tunnel verifies Traefik's certificate (I-3); wg-chores-demo gets its own network (item 17); HSTS seen through Cloudflare matches Traefik (S6). One Traefik recreate, attended. Live 2026-12-22.

## Done-list
- [x] 1. `tls.options.default` (`Docker/Traefik/traefik/dynamic/tls.yml`): TLS 1.2+, ECDHE-ECDSA AES-GCM/CHACHA20 only (as `direct-modern`), `sniStrict: true`. Check: smoke test on `:443` and `:8443`: 1.0/1.1 refused, 1.2/1.3 accepted, CBC-SHA1 suites refused, no SNI refused.
- [x] 2. Tunnel: all 25 HTTPS routes have Origin Server Name = hostname and No TLS Verify off (owner via browser Claude, dashboard only; backdrop-carousel already had it). Check: cloudflared config log has 0 `noTLSVerify:true`; all 26 HTTPS hostnames answer through Cloudflare (200, login redirect, or 404 for the paused news/cve and loyalty-sync's root).
- [x] 3. Checks that call Traefik by IP send the hostname (`post-update.d/Traefik.sh` local-networks, `Due-Dates.sh`); post-update and smoke test green.
- [x] 4. wg-chores-demo only on `traefik_wg_chores_demo` (10.24.27.0/28, demo .4, Traefik .3), `TRUSTED_PROXIES` 10.24.27.3. Check: `wgcdemo.network`, `wgcdemo.isolated-from-v2`, `traefik.wgcdemo-ip`, route 200 with CSP + HSTS.
- [x] 5. CrowdSec bouncer plugin 1.8.5 confirmed (vendored 2026-12-17, loaded since 2026-12-19, no change). Check: `version.go` v1.8.5, "Plugins loaded" lists both, `test_appsec.sh` 0 failed.
- [x] 6. Cloudflare zone HSTS 12 months, includeSubDomains, preload (owner via browser Claude, dashboard). Check: through Cloudflare `max-age=31536000; includeSubDomains; preload` on 200 answers.
- [x] 7. After the Traefik recreate: Traefik log without errors, post-update checks, real SSO login on 2 services.
- [x] 8. Docs: Traefik README (TLS options, HSTS), cloudflared README (Routes), CUSTOMIZATIONS.md, network-ipam-plan, container-hardening; open list and reminders.

## Untouched
- Edge stack config apart from the above; Authentik flows; Cloudflare DNS; `direct-modern`; Traefik's `stsPreload`.

## Known gap
- Forward-auth 302 redirects (wiki, cup, books, notes, requests, …) carry no HSTS: neither Traefik's app headers nor Cloudflare's zone HSTS reach them. Covered once the apex preload ships (includeSubDomains); a fix would be a headers middleware before forward auth on those routers.

## Decisions (2026-12-22)
- `sniStrict` on, after cloudflared sends SNI: Origin Server Name per route, not Match SNI to Host (Cloudflare's docs don't say which name that verifies). No TLS Verify off in the same edit, as already on backdrop-carousel.
- Cipher set = `direct-modern` (certs are EC256).
- HSTS: Cloudflare zone 12 months + preload; Traefik keeps `stsPreload` (apex preload pending).
- Plugin: no change, verify only.
- Tunnel and HSTS edits by a browser Claude from a fixed prompt, tunnel in batches of 5, checked between batches.
- `traefik_wg_chores_demo` keeps a gateway (like `traefik_wg_chores`), so host checks reach the demo.
- Follow-up same day: `sniStrict` refused `beefy-wol` and `tower-wol.fastpi.homelab` (no public cert for `.homelab`); both use the options `lan-selfsigned` without it, check `traefik.lan-wake-pages`.
