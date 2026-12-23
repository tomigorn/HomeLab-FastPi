# Home-Assistant: live check without a standing token

v1 (`archive/ha-live-check.md`) keeps a 10-year token of the HA user "SSO Canary" in `.env`. v2 holds no HA credential between runs: every run is a real canary SSO login, the access lives only for that run.

## What it does
- `live-check trigger …` (same commands, same output): canary gets `homelab-users` and is enabled → real SSO login + TOTP in a headless browser → HA session → the check over that session → the session's refresh token is deleted in HA → group removed, canary disabled. Cleanup also on failure (trap).
- No `HA_TOKEN` any more: the v1 token is revoked in HA and the line removed from `.env` / `.env.example`.
- One run at a time (lock file); the TOTP counter shared with the other canary tests (`~/.local/state/canary-totp-counter`) so no code is sent twice.
- About 30–60 s per run (TOTP window wait).

## Done-list
- [x] Unit tests (cleanup on failure, lock, no token in output) fail first, then pass
- [x] Real run: both toothbrush automations pass, the plug ends in its old state
- [x] After the run: canary `active=False groups=[]`, no refresh token of the canary left in HA (`.storage/auth`), `.env` has no HA token
- [x] Old 10-year token revoked (API call with it → 401)
- [x] The verifier runs the real command; smoke test green; README "Live check" updated

## Decisions
- 2026-12-23 (spec OK): per-run login over a stored token: owner "rather pay with time than with quality or best practice".
- 2026-12-23: `reload` dropped: the canary is a normal HA user, admin-only calls are refused; after a package change HA is restarted.
- 2026-12-23 result: real runs passed for both toothbrush automations (verifier), ~40 s each; the old 10-year token and a stale canary session were deleted by the first run's cleanup. A run switches the plug for real (audible click).
