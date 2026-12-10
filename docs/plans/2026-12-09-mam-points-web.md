# Plan: mam-points Rust rewrite + web page
Spec: `../specs/archive/mam-points-web.md`

| # | Step | Check |
|---|---|---|
| 1 | `Docker/MAM-Points/`: Cargo crate (`points.rs` logic, `store.rs` state/lock/prom, `web.rs` page, `main.rs` CLI), Dockerfile like `mouse/port-updater` (test stage gates, `bin` target), compose, `.env(.example)`, `.gitignore`, checklist row ❌ | files exist |
| 2 | Port the 25 Python tests first, against stubs | `cargo test`: 25 fail |
| 3 | Logic, store, CLI | 25 pass |
| 4 | New tests, then code: Python state file read/written unchanged, alert link line, file lock, page handler (user check, origin check, set, errors, spent-all confirm), CLI usage | pass |
| 5 | `serve` + `health`; `docker build` | test stage green |
| 6 | Back up `state.json`; folder `pi:65067 2775`; binary → `/usr/local/bin/mam-points`, drop `~/.local/bin` symlink; unit: `ReadWritePaths` instead of `StateDirectory`; real CLI commands, restore state; `systemctl start mam-points.service` | status same numbers, journal, prom |
| 7 | Container up (uid 65067, `172.24.0.19`, read-only, `cap_drop: ALL`) | `policy_check.py MAM-Points`, healthy |
| 8 | Yes-first: Authentik app + binding to `tomigorn`; Traefik `mam-points.yml` live | real login, canary refused, outside refused, `docker logs traefik` |
| 9 | Remove Python files, docs, roadmap, smoke test, verifier, `/finish` | |

## Choices
- uid/gid 65067; the state folder is owned by `pi` (writes as owner) with group 65067 setgid (the container writes through the group). No `StateDirectory` in the unit: it would chown the folder back to `pi:pi`.
- Lock: `flock` on `/var/lib/mam-points/.lock` around load → change → save, CLI and page alike.
- Page without JavaScript: server-rendered, "spent all" confirms on a second page; CSP `default-src 'none'`.
- The page writes only the state; `mam_points.prom` is refreshed by the next CLI command or the daily timer (the container gets no textfile mount).
