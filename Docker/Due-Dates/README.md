# Due-Dates

Every date that needs the owner in one place (subscriptions, domain, No-IP confirms, tokens, warranties, reminders) plus the MyAnonamouse points estimate. One private file, one Rust binary (`due-dates`: page, CLI, timers). Spec: `../../docs/specs/archive/due-dates-page.md`.

## Parts
| Part | What |
|---|---|
| Source | `/var/lib/due-dates/due-dates.toml`: `[[due]]` items (fields in `due-dates.example.toml`), `[mam]` (points state), `[fetched]` (written by `build`). Private: not in git, in `Server/5-Backup/backup.sh` |
| Writer | only `due-dates`. Every write: `flock` on `.lock` → read → change → temp file → `fsync` → `rename`; the view `due-dates.json` is rebuilt in the same step. Readers never lock |
| Folder | `/var/lib/due-dates` owner `pi`, group 65064, mode 2775 (setgid): pi writes as owner, the container through the group. No `StateDirectory` in the units (it would chown the folder back) |
| Page | https://due-dates.holy-grail.ch: container `due-dates` (`serve`, uid 65064, read-only, `cap_drop: ALL`, 172.24.0.17), Traefik `dynamic/due-dates.yml`, Authentik app "Due dates" bound to `tomigorn` |
| View | `https://due-dates.holy-grail.ch/due-dates.json`: same schema as before, LAN/VPN without login (beefy's Seerr bar) |
| Timers | `due-dates.timer` every 10 min: `due-dates build` (TLS, RDAP, Authentik token dates from the textfiles → `[fetched]`, only written when changed). `due-dates-mam.timer` 05:43 Europe/Zurich: `due-dates mam check` (Telegram through `_global/scripts/oob-alert.sh`) |
| CLI | `/usr/local/bin/due-dates` (root-owned copy of the image's binary) |

## Readers
| Reader | Reads |
|---|---|
| Telegram warnings | `subscription-alerts` (`_global/scripts/subscription-alerts/`), `due-dates.json`, items with `alert = "telegram"` |
| Seerr bar (beefy) | `/due-dates.json` endpoint, `show = ["seerr"]` |
| ABR bar | `abr-bar-usage` (`Audiobook-Requests/abr-bar-usage/`), `due-dates.json`, `show = ["books"]` |
| Grafana, daily digest | `status-exporter subscriptions` (`due-dates.json`), `status-exporter domains` (the source: domains, No-IP hostnames) |
| Warranties | `inventory check` / `inventory due` (`Server-Specs/inventory/`) compare with the source |
| Notes page | `due-dates md` (`Notes/gen-pages.sh`) |

## Page
| Kind | Control |
|---|---|
| `ddns` | "Confirmed today" (confirmed = today, end = +30 days) + date field |
| `subscription`, `token`, `reminder` | date field |
| `domain`, `warranty`, `info`, lifetime, TLS certificates | read-only |

Items soonest first, red when less than 7 days are left; TLS certificates folded into one row. MAM card as before: estimate, "Set balance", "Spent all → 0" (asks first). A bad date (letters, impossible day) shows the error and saves nothing. Gates: LAN/VPN (`local-networks@file`), Holy Grail login (`authentik@file` + binding), and in the service: `X-authentik-username` = `DUE_DATES_USER`, only from Traefik (`DUE_DATES_ALLOW`, default 172.24.255.3), POST only with `Origin` = `DUE_DATES_ORIGIN`.

## Commands
| Command | Does |
|---|---|
| `due-dates set <id> YYYY-MM-DD` | new date (`ddns`: the confirm day) |
| `due-dates confirm <id>` | No-IP confirmed today |
| `due-dates edit` | `$EDITOR` on a copy; saved only if valid and nobody wrote meanwhile. New or removed items go this way |
| `due-dates md [JSON]` | notes page (Markdown) |
| `due-dates build` | what the 10-min timer runs |
| `due-dates mam status` · `set 51655 [--rate 309.9]` · `spent 25000` · `reset` · `rate 309.9` · `check [--preview]` | MAM points, as the former `mam-points` (rules: [MAM points](#mam-points)) |

## Warnings
| Lead (`lead`) | Stages |
|---|---|
| `[30, 7, 0]` (default) | 🟡 30 days, 🟠 7 days, 🔴 on the date, 🔴 the day after |
| `[5, 3, 1, 0]` (ddns) | 🟡 5, 🟠 3, 🔴 1, 🔴 on the date, 🔴 the day after |

Each stage once per (title, date); a new date starts fresh. `alert = "none"` (default for `kind = "info"`) only lists it. Details: `_global/scripts/README.md` "subscription-alerts".

## Where each date comes from
| Kind | Source |
|---|---|
| Subscriptions, Docker Hub token | by hand (page or `set`): no provider API usable from the host |
| Domain | RDAP via `status-exporter domains`; a `date` set by hand wins (.ch RDAP has no end date, only the anniversary) |
| TLS certificates, Authentik tokens | fetched (`status_certs.prom`, `authentik_tokens.prom`); alerts stay in Prometheus |
| No-IP hostnames | `confirmed` by hand, end = +30 days (no No-IP API) |
| Warranties | `warranty_end` in `Server-Specs/inventory.toml`, copied as `warranty-<inventory id>` (`inventory due` prints the blocks) |

## MAM points
No call to MAM: estimate = `min(99999, points + rate × hours since update)`. `set`, `spent`, `reset`, `rate` start a new epoch; a balance below 90,000 ends the daily alerts. 🟡 ≥ 90,000, 🔴 ≥ 99,999, every day until a new epoch, at most once a day. Metrics `mam_points.prom` (estimate at the last write, rate, last update): written by the CLI and the timer, not by the page.

## Install / update
```
sudo install -d -o pi -g 65064 -m 2775 /var/lib/due-dates                     # first time
docker compose up -d --build
docker build --target bin --output type=local,dest=bin . && sudo install -m 0755 bin/due-dates /usr/local/bin/due-dates
sudo install -m 0644 systemd/due-dates{,-mam}.{service,timer} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now due-dates.timer due-dates-mam.timer
```

## Check
| | |
|---|---|
| Tests | `docker build .` (cargo test gates the build); local: `cargo test` |
| Build by hand | `sudo systemctl start due-dates.service; journalctl -u due-dates -n 5` |
| After an update | `../_global/scripts/post-update-check.sh Due-Dates` |
| Endpoint from beefy | `ssh beefy-direct 'curl -s --resolve due-dates.holy-grail.ch:443:192.168.1.2 https://due-dates.holy-grail.ch/due-dates.json \| head'` |
