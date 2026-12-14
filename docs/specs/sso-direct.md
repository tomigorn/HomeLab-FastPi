# SSO via direct HTTPS (no Cloudflare in the login path)

## Goal
`https://sso.holy-grail.ch` is reached directly on the home IP for every login, so there is one login URL again (password manager, passkeys). Hardening replaces what Cloudflare's WAF did. The apps themselves keep their path (tunnel or direct). Follows [ai-direct-https](ai-direct-https.md); retires `auth.holy-grail.ch` and the AI's own outpost.

## Done-list
| # | Item | Verified by |
|---|---|---|
| 1 | Direct routers for `sso` on the `langtool` entrypoint mirroring `sso.yml` (admin paths LAN/VPN only = 403, open-redirect guard, static without rate limit), `!ClientIP(172.24.0.0/16)`, TLS `direct-modern`, HSTS headers, rate limit; LAN path (websecure) unchanged | hairpin + outside probe: login page 200, `/if/admin/` 403, `?next=//x` 418, no `cf-ray` |
| 2 | Geo filter: only CH + EU/EEA (+ LI, IS, NO) reach `sso` on the direct path; unknown country refused; VPN users arrive from the LAN and are not checked | `CrowdSec/tests/test_appsec.sh` (CH/DE 200, US 403) |
| 3 | CrowdSec AppSec (WAF, `crowdsecurity/appsec-default`: virtual patches + generic rules) in front of the direct login, fails open like the bouncer | `.env` probe from outside 403; canary login passes |
| 4 | DNS: `sso` CNAME `lang-tool.ddns.net`, DNS only, TTL 300 (`Traefik/scripts/sso-direct-dns.sh`, backup/apply/rollback) | `dig @1.1.1.1/@8.8.8.8` = home IP, no `cf-ray`; canary login from outside to a tunnel app and to the AI |
| 5 | AI back on the embedded outpost and `sso` (forward auth + Open WebUI OIDC), AI MFA flows still apply | canary in `ai-users`: login with MFA to the chat page, no Cloudflare IP |
| 6 | Retired: outpost container + Authentik outpost `ai-direct`, `auth` DNS record, `auth-direct.yml`, `10.24.15.4/32` in `TRUSTED_PROXY_CIDRS`, monitoring/smoke on `auth` moved to `sso` | smoke test, `ai-direct-outpost.py` status |
| 7 | Docs: this spec, Traefik/Authentik/CrowdSec READMEs, CUSTOMIZATIONS, wiki AI pages ("login is sso again", "abroad: use the VPN") | review |

## Decisions (2026-12-14)
- Owner: "yes as you recommend. we implement it" (DNS change, edge recreate/restart for this).
- Geo filter in CrowdSec AppSec (`pre_eval` hook with `GeoIPEnrich`, CrowdSec's own GeoLite DB), not a new Traefik geoip plugin: no static change, no Traefik restart, no new component. The bouncer plugin cannot enforce `Country` decisions (stream pulls IP/range only).
- AppSec fails open (`crowdsecAppsecUnreachableBlock/FailureBlock: false`), same stance as the bouncer: a CrowdSec update must not lock everyone out of the only login. LAPI bans stay enforced meanwhile.
- `/static/` skips AppSec and the rate limit (public build files, ~100 per first load), as on `sso.yml`.
- The home IP is in CrowdSec's `home` allowlist, which AppSec honours: hairpin tests from home skip the WAF/geo, so outside tests go through the `gluetun_mouse` VPN exit.
- Lost vs Cloudflare: volumetric DDoS absorption and bot management. Accepted: the home line is the limit; CrowdSec (IP reputation + community blocklist), rate limit, geo filter, WAF and the Authentik lockout policy cover the login itself.
- Zero Trust public hostname `sso.holy-grail.ch` stays until the owner deletes it in the dashboard (✋, unused since DNS no longer points to the tunnel).

## Rollback (fastpi, ~/Projects)
| Step | Rollback |
|---|---|
| DNS | `bash Docker/Traefik/scripts/sso-direct-dns.sh rollback` (sso back to the tunnel CNAME, proxied; `auth` re-created if deleted) |
| Routers / AppSec middleware | delete `Docker/Traefik/traefik/dynamic/sso-direct.yml` (hot reload); the `crowdsec-appsec` middleware is unused then |
| AppSec in CrowdSec | revert `Docker/CrowdSec/config/acquis.yaml` + compose (git), `docker compose up -d` |
| AI back to `auth.holy-grail.ch` (only if `sso` direct is rolled back and the AI must stay off Cloudflare) | restore `auth-direct.yml`, `ai-direct-auth-switch.sh`, `ai-direct-outpost.py`, the `outpost-ai` compose service and `10.24.15.4/32` from git history (commit before "retire auth host"), then the steps of [ai-direct-https](ai-direct-https.md) |

## State (2026-12-14): done 1–7, live
- Test before DNS: hairpin and from outside (`gluetun_mouse`, CH exit) through `sso-direct`: login page 200, admin 403, open-redirect 418, `.env` 403 (AppSec), canary login + MFA → `specs.holy-grail.ch` (tunnel app) OK; Authentik logs the real client IP. AppSec direct: CH/DE 200, US 403 (no ban decision), vpatch 403.
- DNS 17:59: backup, apply; `@1.1.1.1`/`@8.8.8.8` = home IP within a minute; from outside: no `cf-ray`, HSTS preload header, canary login to `specs` via public DNS OK, `cup` → `sso`.
- AI: forward auth on the embedded outpost, Open WebUI `OPENID_PROVIDER_URL` on `sso` (HomeLab-AI-Server); browser test (canary in `ai-users`): `login` PASS (1 code, chat page), `fromother` PASS (normal login, then AI asks the code: per-app flows still apply). Canary cleaned (out of `ai-users`, disabled, Open WebUI account deleted after a DB copy).
- Retired: container `authentik-outpost-ai` + outpost `ai-direct`, `secrets/outpost-ai.env`, `auth` DNS record, `auth-direct.yml`, `ai-direct-auth-switch.sh`, `ai-direct-outpost.py`, `10.24.15.4/32` (server recreated, canary verify OK). Monitoring: `blackbox-direct` probes `sso` (`http_direct_sso`), `sso` out of `blackbox-wan-public`; smoke test "Direct path" + AppSec test; post-update checks `cs.appsec-sso`, `authentik.trusted-proxy`.
- Open: ✋ delete the Zero Trust public hostnames `sso` (and `ai`, ai-direct step 6) in the dashboard (reminders).
- Trap found: listing `crowdsecurity/generic-rules` next to `appsec-default` crash-loops CrowdSec (`duplicated rule id 100`); YAML `apply` strings with `: ` need quotes.
