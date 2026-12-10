# mam-points: Rust rewrite + web page to set the balance

## Goal
Set the MAM bonus-points balance from a small web page instead of a shell on fastpi. `mam-points` gets rewritten in Rust as one binary: the CLI, the daily check and the page all share the same code. Still no calls to MAM.

## How
| Part | What |
|---|---|
| Binary | `Docker/MAM-Points/` (own Docker project: compose, `.env.example`, `.env`, `.gitignore`, checklist row ❌; Rust, static musl, built in Docker like `mouse/port-updater`, tests gate the build). Subcommands as today: `status`, `set N [--rate R]`, `spent N`, `reset`, `rate R`, `check [--preview]`, plus new `serve` |
| Host | the binary is copied out of the image to `/usr/local/bin/mam-points`; `mam-points.timer` (05:43) runs it, Telegram still through `oob-alert.sh` |
| Page | container `mam-points` (`serve`), own uid, read-only, `cap_drop: ALL`, fixed IP on the Traefik network, writes `/var/lib/mam-points/state.json` through a shared group (setgid dir); a file lock keeps the timer and the page from writing at the same time |
| Route | `https://mam-points.holy-grail.ch`, Traefik `mam-points.yml`: `local-networks@file` (LAN + VPN), `authentik@file`, outpost callback router, no public DNS, no Cloudflare change |
| Access | Authentik app "MAM points", single-app proxy provider, **policy binding to the user `tomigorn` only** (no group). The app also refuses any request whose `X-authentik-username` is not `tomigorn`, and accepts POSTs only from its own origin |
| Old code | `mam-points.py` and `test_mam_points.py` are removed once the Rust binary passes the ported tests and runs live |

## Done-list
| # | Item | Verified by | ✓ |
|---|---|---|---|
| 1 | All 25 existing tests ported to Rust and passing (same messages, thresholds, epochs, daily `last_alert`, input rules, prom output) | `docker build` (test stage) | ✅ 44 tests gate the build |
| 2 | The existing `/var/lib/mam-points/state.json` is read unchanged (no reset of balance, rate or epoch) | `mam-points status` before/after, same numbers | ✅ same numbers before/after |
| 3 | CLI on the host: `status`, `set`, `spent`, `reset`, `rate`, `check --preview` work as before | real commands (state backed up and restored) | ✅ real commands, state restored |
| 4 | Timer: `systemctl start mam-points.service` runs the Rust binary, same result as before | journal + prom file | ✅ journal + prom |
| 5 | 🟡/🔴 alert ends with a link `https://mam-points.holy-grail.ch` (CLI command stays below it) | `mam-points check --preview` in Telegram | ✅ owner saw the preview 2026-12-10 |
| 6 | Page shows: estimate, rate, last update, when 90,000 and 99,999 are reached | verifier screenshot | ✅ verifier |
| 7 | Page form "Set balance" (balance, optional rate) saves and the page shows the new values; bad input (letters, > 99,999, rate ≤ 0) shows the CLI's error, nothing saved | verifier screenshots: page, after save, error | ✅ verifier |
| 8 | Button "Spent all → 0" asks for confirmation, then sets 0 | verifier screenshot | ✅ verifier |
| 9 | Phone width: form usable, no horizontal scroll | verifier screenshot at phone width | ✅ verifier |
| 10 | Login as `tomigorn` works; another Holy Grail user (canary) gets refused; outside LAN/VPN refused | real login + canary login + `curl` from outside the allow list | ✅ owner login 2026-12-10, canary refused, outside 403, forged header 403 |
| 11 | Container passes `policy_check.py`; Traefik log clean after the route change | real commands | ✅ 0 violations, log clean |
| 12 | READMEs (`_global/scripts` points to the new project, `MAM-Points/README.md`), roadmap updated; `smoke-test.sh` green | read + real command | ✅ README pointer, smoke 182 pass (2 unrelated fails) |

## Untouched
- No calls to MyAnonamouse, no bonus purchases (MAM rules).
- No Telegram input, no Home Assistant change.
- Authentik's login flow, stages and other bindings; Cloudflare DNS and tunnel.
- The alert thresholds, timing (05:43) and the once-per-day rule.

## Yes-first steps (asked before applying)
- Creating the Authentik app and its user binding (SSO policy binding).
- Traefik route goes live (Traefik reloads dynamic files; log checked after).

## Decisions
- 2026-12-09: input only on a web page; no input in Telegram or Home Assistant, Telegram alerts stay notification-only.
- 2026-12-09: actions are "set balance (optional rate)" and "spent all → 0"; `spent N` and `rate R` stay CLI-only.
- 2026-12-09: access for the user `tomigorn` only, not a group.
- 2026-12-09: LAN + VPN only, no public hostname.
- 2026-12-09: rewrite the whole tool in Rust (one binary for CLI, timer and page), not Python.
- 2026-12-09: the Telegram alert links to the page.
- 2026-12-09: the page answers only Traefik's address (`MAM_POINTS_ALLOW`); the page writes only state.json, `mam_points.prom` follows on the next CLI or timer run.
- 2026-12-10: next step: one private page for MAM points, No-IP and all other due dates (new name and URL), separate spec.
