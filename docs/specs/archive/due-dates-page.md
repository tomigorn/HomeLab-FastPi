# Due dates page: one private file, one Rust tool, one page

## Goal
Every due date (subscriptions, No-IP, domain, tokens, warranties, reminders) and the MAM points state live in **one private file**, the single source for every reader. One page at `due-dates.holy-grail.ch` (LAN/VPN, `tomigorn` only) shows them all and sets dates. All Python in this chain becomes Rust.

## How
| Part | What |
|---|---|
| Source file | `/var/lib/due-dates/due-dates.toml`, outside git, in `backup.sh`. Same `[[due]]` fields as today, plus `[mam]` (balance, rate, epoch, last alert) and `[fetched]` (RDAP domain date, Authentik token dates; never overwrites a date set by hand). The repo keeps only `due-dates.example.toml` with made-up items |
| Writer | only the Rust `due-dates` binary (page in its container, CLI and timers on the host). Every write: `flock` on `.lock` → read → change → temp file → `fsync` → `rename`. Folder `pi:<container gid>` 2775 setgid, like MAM points today |
| Readers | never lock (the rename always leaves a whole file). Containers mount read-only. `due-dates.json` stays as a generated view, same schema as today, rewritten on every change, so beefy's Seerr bar (via `/due-dates.json`) needs no change |
| Page | `https://due-dates.holy-grail.ch/`: MAM points card (as now: set balance, spent all) + one row per item; controls from `kind`: `ddns` "Confirmed today" button + date field; `subscription`, `token`, `reminder` date field; `lifetime`, `domain`, `warranty`, `info` read-only. No add/delete: new items by hand in the file |
| Access | LAN/VPN only (`local-networks@file`) + Authentik app bound to user `tomigorn` + the app's own user/Origin/source checks (as MAM points). `/due-dates.json` stays LAN/VPN without login (beefy) |
| Rust rewrites (same commands, same output) | `due_dates.py` (build), `mam-points` (merged in: `due-dates mam status|set|spent|reset|rate|check`), `subscription-alerts.py` (Telegram), `status_exporter.py` (all four modes: certs, domains, subscriptions, indexers), `abr_bar_usage.py` (ABR bar), `inventory.py` (md, check, due). Each tool keeps its folder; tests gate its Docker build; binaries go to `/usr/local/bin` |
| Removed | `MAM-Points` project (container, `mam-points.holy-grail.ch` route, its Authentik app → renamed "Due dates" with the new host), the caddy `due-dates` container, every Python file above and its tests |

## Done-list
| # | Item | Verified by |
|---|---|---|
| 1 | Each Rust tool gives the same output as its Python original on the same input: `due-dates.json`, every `.prom` file, Telegram texts, ABR `usage.json`, inventory page and `check`/`due` | differential run, diff empty |
| 2 | Today's dates and MAM state are in the new file, nothing lost (backup of `due-dates.toml` and `state.json` first) | `due-dates mam status` and `due-dates.json` before/after equal |
| 3 | Two writers at once (page + timer, 100 parallel writes in a test) lose no change; a reader never sees a half file | test + real run |
| 4 | Page: all items, days left, red < 7 days; MAM card as now | verifier screenshot |
| 5 | "Confirmed today" on a No-IP row sets confirmed = today (+30 days end); a date field saves; bad date shows an error, nothing saved | verifier screenshots |
| 6 | Read-only kinds show no control; phone width without horizontal scroll | verifier screenshot |
| 7 | Login as `tomigorn` works; canary refused; outside LAN/VPN refused; `/due-dates.json` from LAN without login 200, from outside 403 | real login, canary, `curl` |
| 8 | Readers unchanged for users: Seerr bar (beefy), ABR bar, Telegram, Grafana, digest, notes page | real pages + `status_*.prom` + a `--test` Telegram run |
| 9 | `mam-points.holy-grail.ch` gone (or redirects), MAM-Points container removed, no Python left in this chain | `grep`, `docker ps`, `curl` |
| 10 | Containers pass `policy_check.py`; Traefik log clean; post-update checks; `smoke-test.sh` green (except known unrelated) | real commands |
| 11 | READMEs (Due-Dates, status-exporter, Audiobook-Requests, Server-Specs, `_global/scripts`), CUSTOMIZATIONS, hardening table, checklist, roadmap updated | read |

## Untouched
- beefy repo (Seerr bar reads the same JSON).
- Alert thresholds, stages, times; Grafana alert rules; digest format.
- Authentik login flow, stages, other bindings. No calls to MyAnonamouse.
- Pushed git history (the old public `due-dates.toml` stays in it).

## Yes-first steps
- Authentik: rename the MAM points app to "Due dates", new external host.
- Traefik: page route on `due-dates.holy-grail.ch`, remove `mam-points.yml`.
- Moving the live MAM state into the new file (one-way).

## By hand (owner)
- Remove the Cloudflare public hostname `due-dates.holy-grail.ch` (page stays LAN/VPN).

## Decisions
- 2026-12-10: URL `due-dates.holy-grail.ch`; LAN/VPN only (Cloudflare entry not needed).
- 2026-12-10: one file is the single source for every reader; writes locked; data private, not in git.
- 2026-12-10: MAM points state goes into the same file (`[mam]`).
- 2026-12-10: everything in this chain to Rust in one go, including all of `status_exporter.py` and `inventory.py`; goes live all at once.
- 2026-12-10: page edits dates only; new items by hand in the file.
- 2026-12-10: spec OK; tests: Rust output byte-identical to Python on today's real data and the existing fixtures, every current Python test ported, the 100-parallel-writes lock test, page input rules (valid date saves; letters, impossible days and edits to read-only kinds refused).
- 2026-12-10 (with the spec OK): alert bookkeeping (which stage was sent) stays in its own state file, not in the source file; `due-dates.json` kept as a generated view so beefy needs no change.
- 2026-12-10 (before the cutover): yes-first steps approved (Authentik rename, Traefik route, MAM state move). Texts naming the old repo file point to the page, `due-dates set` and `inventory`. Parser-wording differences on broken input accepted. status-exporter keeps `ring` and the built-in Mozilla roots. TLS certificates fold into one row on the page.
- 2026-12-10: cutover live. Verified: 1 differential, 2 before/after equal, 3 real run (12 page saves during 60 builds), 4–7 verifier (owner login ✋), 8 exporters + Telegram --test + notes, 9, 10 (smoke: 3 unrelated failures).
