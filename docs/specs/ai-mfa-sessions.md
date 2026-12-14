# AI chat: second factor and sessions

Before health data goes into the AI chat (`ai.holy-grail.ch`, apps `ai` + `ai-login`): MFA for `ai-users`, short sessions, brute-force lockout on both login hosts. Owner yes 2026-12-14 ("all others we must fix").

## What it does
| Part | Value |
|---|---|
| Sign-in when coming to the AI first | flow `ai-authentication`: same username/password page, code from the authenticator app (stage `ai-mfa-validation`), session 12 h, no "stay signed in" |
| Already signed in elsewhere (other app, up to 30 days) | flow `ai-authorization`: asks the code again, then not for 12 h in that browser (signed cookie `authentik_mfa`) |
| No authenticator yet | set up an authenticator app (TOTP); passkeys not offered: WebAuthn is bound to the host, a passkey made on `auth.holy-grail.ch` fails on `sso.holy-grail.ch` |
| Allowed second factors | authenticator app, passkey, recovery codes (no e-mail/SMS) |
| Forward auth `ai-proxy` | 12 h (was 24 h) |
| OIDC `ai-login` | refresh 12 h (was 30 days) |
| Open WebUI | `JWT_EXPIRES_IN` 12 h (was 4 weeks), cookies Secure + SameSite=Lax |
| Lockout | reputation policy `homelab-brute-force-lockout` also on both AI flows; one score per IP + username, same on `sso` and `auth` |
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
- ❌ first-time setup inside the AI sign-in: the app gets set up, the AI code check then fails ("No compatible device class allowed"); owner decision in reminders
- ✅ canary cleaned: out of ai-users, disabled, own TOTP restored, reputation cleared, Open WebUI account deleted (DB backup first)

## Decisions
- 2026-12-14: app-specific flows on the two AI providers, not a change to the default login: nobody else's login changes.
- 2026-12-14: CrowdSec reads only Traefik's log, so it never sees failed SSO logins; the Authentik lockout covers them. Adding Authentik logs = owner decision (reminders).
