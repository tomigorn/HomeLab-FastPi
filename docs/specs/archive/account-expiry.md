# Accounts with an end date

## Goal
A guest account gets an end date and is disabled on that day without anyone remembering it.

## How
| Part | What |
|---|---|
| Date | user attribute `expires_on` (`YYYY-MM-DD`); on an invite it sits in the fixed data and Authentik copies it to the account at sign-up |
| Job | `Docker/Authentik/scripts/account-expiry.sh run`, timer daily 22:20 Europe/Zurich, catch-up if missed |
| Effect | account inactive, sessions ended, Telegram message; never deleted |
| Never touched | superusers, `akadmin`, `tomigorn`, accounts without a date |

## Done-list
| # | Item | Verified by |
|---|---|---|
| 1 | Past date: account disabled, sessions ended, login refused | ✅ canary, real login, 2026-12-22 |
| 2 | Future date or no date: untouched | ✅ canary, 2026-12-22 |
| 3 | Protected accounts and unreadable dates are refused | ✅ 2026-12-22 |
| 4 | Date on an invite reaches the account | 🟡 checked with Authentik's own write function; open: the first real sign-up |
| 5 | Timer, tests, README, `CUSTOMIZATIONS.md`, post-update check | ✅ 2026-12-22 |

## Decisions
- 2026-12-22: own small job, because Authentik's scheduled deactivation needs an Enterprise licence.
- 2026-12-22: fixed calendar date, not counted from the sign-up.
