# AI chat via direct HTTPS (no Cloudflare in the content path)

## Goal
`https://ai.holy-grail.ch` is reached directly on the home IP: TLS ends at Traefik on fastpi, so no third party (Cloudflare) can read chats, files or logins. Same proven idea as the `langtool` entrypoint (LanguageTool, WG-Chores), but hardened beyond it.

## Done-list
| # | Item | Verified by |
|---|---|---|
| 1 | DNS: `ai.holy-grail.ch` "DNS only" (grey cloud) as a CNAME to the existing No-IP name, so it follows home IP changes; Cloudflare tunnel ingress for `ai` removed | `dig` shows no Cloudflare IP; `cf-ray` header gone |
| 2 | The login for AI users also avoids Cloudflare: a direct SSO hostname (e.g. `auth.holy-grail.ch`, DNS only) on the direct entrypoint, used by the `ai` forward-auth outpost and the `ai-login` OIDC provider; the public `sso.holy-grail.ch` for other apps unchanged | browser trace of a full login: no request to a Cloudflare IP |
| 3 | Hardened beyond `langtool`: TLS 1.2+ (prefer 1.3) with modern ciphers only, HSTS, strict security headers + CSP for the AI route, no trusted forwarded headers on the direct entrypoint (client IP = TCP peer), CrowdSec + rate limit, request body limit fitting uploads, only `ai`/`auth` routers on the direct path | testssl/curl checks, header check, spoofed X-Forwarded-For ignored |
| 4 | Existing protections stay: Authentik forward-auth + group `ai-users`, wake gate, `custom.css` no-store | real login as a member and refused non-member |
| 5 | Monitoring: external reachability check (from outside via a public probe or the VPN path), cert expiry, alert on failure | smoke test + alert rule |
| 6 | Docs: Traefik/Authentik READMEs, CUSTOMIZATIONS, wiki privacy page ("Cloudflare is not in the path any more"), security review page | review |

## Untouched
- Other apps and `sso.holy-grail.ch` stay on Cloudflare.
- LanguageTool / WG-Chores routes unchanged.

## Decisions (2026-12-14)
- Owner chose option D (direct HTTPS) over VPN-only.
- `ai.holy-grail.ch` keeps its URL (DNS only) — ⭐ over a new ddns name.
- Needs the owner's yes at the moment it happens: Cloudflare DNS/tunnel change, any Traefik/Authentik restart (static entrypoint/TLS options), Authentik provider/outpost URL change.

## State (2026-12-14)
Live (dynamic, hot reload): `Docker/Traefik/traefik/dynamic/ai-direct.yml`, `auth-direct.yml` on `langtool`; cert `auth.holy-grail.ch` (DNS-01); smoke test "AI direct path"; Prometheus `blackbox-direct` + `DirectPathDown`. Switched 2026-12-14 (steps 1–5): `ai`/`auth` DNS only → home IP; `ai` forward-auth on the own outpost `authentik-outpost-ai` (login on `auth.holy-grail.ch`); Open WebUI OIDC on `auth.holy-grail.ch`; `sso.holy-grail.ch` unchanged for every other app.

Design: reuse `langtool` (no static change, no restart): same real-ip + CrowdSec as `websecure`, its strict `encodedCharacters` fit Open WebUI (0 hits in 14 days), its forwarded-header trust (docker gateway only) is made unreachable by `!ClientIP(172.24.0.0/16)`. Details: Traefik README "AI without Cloudflare".

Tested: TLS 1.0/1.1 and TLS 1.2 CBC refused, TLS 1.3 with X25519MLKEM768; hairpin to the public IP arrives with the real WAN IP and hits `ai-direct`; spoofed `X-Forwarded-For`/`Cf-Connecting-Ip` ignored; docker-gateway source gets 404; HSTS/CSP/COOP on the login redirect; Open WebUI sign-in page under the CSP: 0 violations (Playwright); login flow page on `auth.holy-grail.ch` renders with no failed request; OIDC discovery there returns issuer `https://auth.holy-grail.ch/application/o/ai-login/`; admin paths not served.

Tested after the switch (canary in `ai-users`, Playwright): login direct and LAN to the chat, a chat answer, a file upload; 0 CSP violations; only `ai`/`auth` hosts, no Cloudflare IP, no `cf-ray`; `cup` still on `sso`.

Fix 2026-12-14 (first switch looped `ai/` → `auth/authorize` → callback → `/`, outpost `InvalidIssuer`): the outpost fetches tokens from `http://authentik-server:9000` claiming `Host: auth.holy-grail.ch` + `X-Forwarded-Proto: https`; Authentik ignored the header from the untrusted outpost IP and issued `iss=http://…`. Now `10.24.15.4/32` (outpost, pinned) is in `AUTHENTIK_LISTEN__TRUSTED_PROXY_CIDRS` (server recreate).

Superseded 2026-12-14 by [sso-direct](sso-direct.md): `sso.holy-grail.ch` itself is direct now, the AI logs in there again; `auth.holy-grail.ch`, `auth-direct.yml`, the outpost `authentik-outpost-ai` and `10.24.15.4/32` are retired (steps 1–4 below are history).

## Switch (owner's yes; one step at a time, check, else roll back)
Done 2026-12-14: 1–5 (step 1 needs `10.24.15.4/32` in `TRUSTED_PROXY_CIDRS`, see State). Open: 6, 7.

| # | Step (fastpi, ~/Projects) | Check | Rollback |
|---|---|---|---|
| 1 | `cd Docker/Authentik && docker compose exec -T -e MODE=apply server ak shell < scripts/ai-direct-outpost.py 2>/dev/null \| sed -n 's/^AI_OUTPOST_TOKEN /AUTHENTIK_TOKEN=/p' > secrets/outpost-ai.env && chmod 600 secrets/outpost-ai.env && docker compose --profile ai-direct up -d outpost-ai` | `docker logs authentik-outpost-ai` connected; `MODE=status` lists both outposts | `docker compose --profile ai-direct rm -sf outpost-ai`; `MODE=rollback` |
| 2 | `bash Docker/Traefik/scripts/ai-direct-auth-switch.sh apply` | `docker logs --since 1m traefik`; `curl -s -o /dev/null -w '%{redirect_url}' https://ai.holy-grail.ch/` → `auth.holy-grail.ch`; `cup.holy-grail.ch` still → `sso` | `… rollback` |
| 3 | Owner (or canary in `ai-users`) logs in on `ai.holy-grail.ch`, opens a chat, sends a message, uploads a file; DevTools console: no CSP error | login only touches `ai`/`auth` hosts | step 2 rollback; CSP problem: drop the directive in `ai-direct-headers` |
| 4 | HomeLab-AI-Server (other repo): Open WebUI `OPENID_PROVIDER_URL=https://auth.holy-grail.ch/application/o/ai-login/.well-known/openid-configuration`, `extra_hosts: ["auth.holy-grail.ch:192.168.1.2"]`, recreate | "Continue with Holy Grail" → `auth.holy-grail.ch`, login works | old URL, recreate |
| 5 | `bash Docker/Traefik/scripts/ai-direct-dns.sh backup` then `… apply` (ai → CNAME to the home DDNS name (`HOME_DDNS`) DNS only, `auth` new, TTL 300) | `dig +short ai.holy-grail.ch @1.1.1.1` = home IP; `curl -sI https://ai.holy-grail.ch/ \| grep -i cf-ray` empty; smoke test; `blackbox-wan-*` unaffected | `… rollback` (record back to the tunnel CNAME, proxied; `auth` deleted) |
| 6 | Cloudflare Zero Trust → Networks → Tunnels → Public hostnames: delete `ai.holy-grail.ch` (keep the DNS record when asked) | `curl` still 302 without `cf-ray` | re-add hostname `ai.holy-grail.ch` with the service URL noted before deleting |
| 7 | After a day: blackbox `http_direct_ai` Location regex to `auth` only; smoke check "ai DNS not Cloudflare"; wiki privacy page ("Cloudflare is not in the path"); security review #1/#2 closed | | |
