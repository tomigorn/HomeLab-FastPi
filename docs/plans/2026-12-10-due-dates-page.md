# Plan: due dates page, one private file, all Rust
Spec: `../specs/archive/due-dates-page.md`

Every step test-first: port the Python tests, watch them fail against stubs, then code; then a differential run (`diff` of Rust vs Python output on today's real data and the fixtures). The Python stays live until the cutover (step 9).

| # | Step | Check |
|---|---|---|
| 1 | `Docker/Due-Dates/` becomes the `due-dates` crate (layout of MAM-Points: Dockerfile with test-gated build and `bin` target). `file.rs`: parse `due-dates.toml` (`[[due]]` rules of `due_dates.py load_source`, `[mam]`, `[fetched]`); writes through `toml_edit` (comments and order kept), `flock` on `.lock`, temp → `fsync` → `rename` | ported `test_due_dates.py` tests + 100 parallel writes lose nothing + a reader never sees a half file |
| 2 | `build` (fetched textfiles → `[fetched]` when changed, `due-dates.json` view) and `md` | diff vs `due_dates.py build` / `md` on today's data and fixtures: empty |
| 3 | MAM-Points code moved in: `due-dates mam status\|set\|spent\|reset\|rate\|check`, state in `[mam]`, `mam_points.prom` as now | MAM-Points tests ported, pass |
| 4 | Date edits: `due-dates set <id> <date>`, `due-dates confirm <id>` (ddns); refused: letters, impossible days, read-only kinds, unknown id | tests |
| 5 | Page `serve`: MAM card + one row per item (days left, red < 7), controls by kind, same gates as MAM points (user, Traefik source, Origin), no JavaScript | handler tests |
| 6 | `subscription-alerts` crate in `_global/scripts/subscription-alerts/` | ported tests; diff of rendered texts and digest notes vs Python |
| 7 | `status-exporter` crate in `grafana/status-exporter/` (certs, domains, subscriptions, indexers) | ported tests; diff of every `.prom` vs Python |
| 8 | `abr-bar-usage` crate in `Audiobook-Requests/abr-bar-usage/`; `inventory` crate in `Server-Specs/inventory/` | ported tests; diff of `usage.json`, inventory page, `check`, `due` |
| 9 | Cutover, all at once: backup of `due-dates.toml`, `state.json`, `due-dates.json`; folder `/var/lib/due-dates` `pi:65064` 2775 setgid; new file = repo toml + `[mam]` from `state.json`; binaries to `/usr/local/bin`; units switched (no `StateDirectory`); container `due-dates` (uid 65064, 172.24.0.17) replaces caddy; MAM-Points container down. Yes-first: Authentik app rename + host, Traefik route, MAM state move | done-list 2, 3, 8; `policy_check.py`; post-update checks |
| 10 | Remove Python + tests, `MAM-Points` project, `mam-points.yml`; repo `due-dates.toml` → `due-dates.example.toml` (made-up items); `backup.sh` gets `/var/lib/due-dates` | done-list 9, `smoke-test.sh` |
| 11 | Docs (spec item 11), verifier (items 4–7), `/finish`, commits in chunks | done-list |

## Choices
- One crate per tool in its own folder; the three readers of the source (`due-dates`, `status-exporter domains`, `inventory`) each parse only the fields they need (no shared crate: each Docker build sees only its folder).
- `fetched.json` is dropped: its content moves into `[fetched]`; nobody else reads it. `build` writes the source only when `[fetched]` changed.
- Page writes: `[mam]` and the dates of `subscription`, `token`, `reminder` (`date`), `ddns` (`confirmed`). The JSON view is rebuilt after every write, by the writer, under the same lock.
- Container: name, uid 65064 and IP 172.24.0.17 of today's `due-dates` (caddy); MAM-Points' 65067 and 172.24.0.19 are freed.
- `inventory check` tests run against `due-dates.example.toml` (the real file is private); `inventory check` on the host reads `/var/lib/due-dates/due-dates.toml`.
