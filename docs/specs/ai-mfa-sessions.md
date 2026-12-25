# AI chat: second factor and sessions

Before health data goes into the AI chat (`ai.holy-grail.ch`, apps `ai` + `ai-login`): MFA for `ai-users`, short sessions, brute-force lockout on both login hosts. Owner yes 2026-12-14 ("all others we must fix").

## What it does
| Part | Value |
|---|---|
| Sign-in when coming to the AI first | flow `ai-authentication`: same username/password page, code from the authenticator app (stage `ai-mfa-validation`), session 14 days, no "stay signed in" |
| Already signed in elsewhere (other app, up to 30 days) | flow `ai-authorization`: asks the code again, then not for 14 days in that browser (signed cookie `authentik_mfa`) |
| No authenticator yet | set up an authenticator app (TOTP); passkeys not offered: WebAuthn is bound to the host, a passkey made on `auth.holy-grail.ch` fails on `sso.holy-grail.ch` |
| Allowed second factors | authenticator app, passkey, recovery codes (no e-mail/SMS) |
| Forward auth `ai-proxy` | 14 days (was 24 h, 12 h, 7 days) |
| OIDC `ai-login` | refresh 14 days (was 30 days, 12 h, 7 days) |
| Open WebUI | `JWT_EXPIRES_IN` 14 days (was 4 weeks, 12 h, 7 days), cookies Secure + SameSite=Lax |
| Lockout | reputation policy `homelab-brute-force-lockout` also on `ai-authentication` (removed from `ai-authorization` 2026-12-16, see Decisions); one score per IP + username, same on `sso` and `auth`; CrowdSec bans an IP after 6 failures in ~2 min (Authentik log) |
| Score give-back | after an accepted code in `ai-authorization`, +1 for that IP + username while below 0 (policy `ai-reputation-restore`, order 20); wrong codes still count |
| Other apps | unchanged (default login, 1 day / 30 days) |

Scripts: `Docker/Authentik/scripts/ai-mfa.sh status|apply|rollback`, `ai-mfa-browser-test.cjs`, `canary-totp.sh`; HomeLab-AI-Server `Docker/Open-WebUI/session_ttl.py`.

## Done-list
- ✅ backup first: DB dump + provider values (`backups/ai-mfa-before.json`), Open WebUI compose + DB backups
- ✅ AI login with the app as canary in ai-users on the direct path: one code, chat loads
- ✅ signed in on the normal login first: AI asks the code again, chat loads
- ✅ wrong code refused, chat not reached
- ✅ canary outside ai-users: normal login + another app (specs) unchanged
- ✅ cookie flags seen in the browser (table in the Authentik README)
- ✅ lockout denies a test IP on the normal login and both AI flows; a real run locked the canary out on the direct path after 5 refused codes
- ✅ first-time setup inside the AI sign-in (fixed 2026-12-14): cause = logo/icon under `/files/media/public/` on `auth.holy-grail.ch` redirected to the AI by `auth-direct-home`, the second authorize replaced the open flow; fix `` PathPrefix(`/files/media/public/`) `` in `auth-direct.yml` (only media path the login page loads: brand logo + favicon; background is `/static/`). Browser test: enrol PASS (setup code + one AI code, chat loads, no `ASSET_REDIRECT`), then login with TOTP PASS
- ✅ recovery code ("lost phone"): a recovery code signs in to the AI and is used up (canary, 2026-12-14)
- ✅ CrowdSec reads Authentik's log (`firix/authentik`, docker datasource over `socket-proxy-crowdsec`): a real failed login parsed; 7 failures for a test IP → alert, ban, sso 403; test decision removed
- ✅ score give-back (2026-12-16): 6 `fromother` re-checks from one IP passed, that IP's row stayed 0 (before: −1 per re-check); `wrong` lowers it (−3); `lockout-engage-test.sh` denies at −5 on `ai-authentication` and the default login; rerun of `ai-mfa.py apply` keeps it and the impossible-travel deny
- ✅ canary cleaned: out of ai-users, disabled, own TOTP restored, reputation cleared, Open WebUI account deleted (DB backup first)

## Decisions
- 2026-12-14: app-specific flows on the two AI providers, not a change to the default login: nobody else's login changes.
- 2026-12-14: CrowdSec reads Authentik's log too (owner yes): docker datasource through a GET-only socket proxy, not docker.sock in CrowdSec.
- 2026-12-14: Authentik lockout stays "IP or username": per-IP counting stops spraying; at home Authentik sees LAN addresses (AdGuard), only a hairpin login shares the WAN IP; CrowdSec never bans the home IP (allowlist).
- 2026-12-16 (owner yes): Fix 2026-12-16: removed from `ai-authorization` (owner yes): there the user is known, so the score also summed the username over every IP, and each AI code re-check while signed in elsewhere costs 1 point that no login stage gives back; after ~5 re-checks in 24 h every fresh AI login (private tab, new device) ended in "Permission denied". The lockout stays on `ai-authentication` and the normal login (IP check); a re-check needs an existing session plus a TOTP code, and CrowdSec bans after 6 refused codes. Repro: seeded -5 on the username from another IP → fresh AI login denied before, passes after.
- 2026-12-16 (owner, "7 days it is"): code re-check and AI sessions 12 h → 7 days per device (stage threshold, login stage, ai-proxy, ai-login refresh, Open WebUI JWT); applied live, backup ~/.cache/claude-work/ai-denied/backup/ai-mfa-ttl-before-7d.json.
- 2026-12-16 (owner, "all as recommended"): give the point back after an accepted code in `ai-authorization` (expression policy on a deny stage at order 20, evaluated when reached, always false), capped at 0, instead of re-binding the lockout there.
- 2026-12-25 (owner, "once every 14 days"): all five values 7 → 14 days; checked with a real browser login (all AI cookies 336 h), DB dump `backups/authentik-db-2026-12-25-pre-ai-14d.dump`.
