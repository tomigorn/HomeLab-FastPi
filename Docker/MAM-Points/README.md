# MAM-Points

Estimates the MyAnonamouse bonus points and warns in Telegram before the cap. **No call to MAM** (its rules forbid automating unlisted endpoints): last known balance + earning rate = estimate. One Rust binary: CLI, daily check and the web page. Spec: `../../docs/specs/archive/mam-points-web.md`.

## Parts
| Part | What |
|---|---|
| CLI | `/usr/local/bin/mam-points` (host, root-owned copy of the image's binary) |
| Timer | `systemd/mam-points.{service,timer}`: daily 05:43 Europe/Zurich (outside the DST hour and the nightly jobs), catch-up if missed; Telegram through `_global/scripts/oob-alert.sh` (`MAM_POINTS_OOB`) |
| Page | https://mam-points.holy-grail.ch: container `mam-points` (`serve`, uid 65067, read-only, `cap_drop: ALL`, 172.24.0.19), Traefik `dynamic/mam-points.yml` (LAN/VPN, Holy Grail login), Authentik app "MAM points" bound to the user `tomigorn` only (`../Authentik/scripts/provision-mam-points-sso.py`) |
| State | `/var/lib/mam-points/state.json` (same format as the old Python tool), `.lock` (flock: timer, CLI and page never write at once). Folder `pi:65067` 2775 setgid: pi writes as owner, the container through the group |
| Metrics | `/var/lib/node-exporter/textfile/mam_points.prom`: `mam_points_estimated` (at the last write), `mam_points_rate_per_hour`, `mam_points_last_update_timestamp_seconds`. Written by the CLI and the timer, not by the page (no textfile mount): after a page save it updates at the next run |

## Use
| | |
|---|---|
| Estimate | `min(99999, points + rate × hours since update)` |
| Commands | `mam-points status` · `set 51655 [--rate 309.9]` · `spent 25000` · `reset` (= set 0) · `rate 309.9` · `check [--preview]` (timer; `--preview` sends one sample 🟡 with made-up points) · `serve`, `health` (container) |
| Page | shows estimate, rate, last update, when 90,000 and 99,999 are reached; "Set balance" (balance, optional rate) = `set`; "Spent all → 0" (asks first) = `reset`. `spent` and `rate` stay CLI-only |
| Epoch | `set`, `spent`, `reset`, `rate` each start a new epoch; a new balance below 90,000 ends the daily alerts (`rate` keeps the balance, so they go on) |
| Alerts | 🟡 estimate ≥ 90,000 (days until the cap), 🔴 ≥ 99,999 (points wasted), **every day** until a new epoch, at most one per day (Zurich date, `last_alert`). Both reached: only 🔴. Each ends with the page link, then `mam-points set <balance> --rate <points/hour>`. A failed send retries on the next run |
| Input | balance 0–99,999, spent > 0 and ≤ estimate, rate > 0; `51,655` accepted. The page shows the CLI's error and saves nothing |

## Access (page)
| Gate | Where |
|---|---|
| LAN + VPN only, no public DNS name | Traefik `local-networks@file` |
| Holy Grail login, app bound to `tomigorn` | `authentik@file` + Authentik binding |
| Only `X-authentik-username` = `MAM_POINTS_USER`, only from Traefik (`MAM_POINTS_ALLOW`, default 172.24.255.3), POST only with `Origin` = `MAM_POINTS_ORIGIN` | the service |

## Install / update
```
cd ~/Projects/Docker/MAM-Points
sudo chgrp 65067 /var/lib/mam-points && sudo chmod 2775 /var/lib/mam-points   # first time
docker compose up -d --build
docker build --target bin --output type=local,dest=bin . && sudo install -m 0755 bin/mam-points /usr/local/bin/mam-points
sudo install -m 0644 systemd/mam-points.{service,timer} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now mam-points.timer
```
No `StateDirectory` in the unit: it would chown the folder back to `pi:pi` and lock the page out.

## Check
| | |
|---|---|
| Tests | `docker build .` (cargo test gates the build); local: `cargo test` |
| Timer by hand | `sudo systemctl start mam-points.service`, then `journalctl -u mam-points -n 5` |
| After an update | `../_global/scripts/post-update-check.sh MAM-Points` (health, outside → 403, forged header → 403, folder rights) |
