# Drop InfluxDB, keep Prometheus only

Goal: one metrics store on fastpi. InfluxDB 2.10.3 and Telegraf go; their data and readers move to Prometheus, history included. Source: latency review 2026-11 (310 MB RAM, 106 GB fewer disk writes per 28 days) and night review L6 (InfluxDB hits its 1 GiB RAM limit).

## Today (2026-12-23)

| Writer | Bucket | Retention | Readers |
|---|---|---|---|
| Telegraf 1.41.0 (cpu, mem, swap, disk, net, system, processes, kernel, file, docker; 30 s) | `rpi` | infinite | Grafana `fastpi-resources`, `cve-feed-resources`, `languagetool-watch`; Activity (Rust `influx.rs`, container figures for Audiobookshelf and mouse) |
| Home Assistant (UI config entry, whole `sensor` domain) | `homeassistant` | 1 year | Grafana (power, temperatures); HA `recorder.yaml` excludes 9 sensors because InfluxDB keeps them |
| `usage-collector` (Seerr requests, Jellyfin plays, ABS listening; events with their own timestamps) | `usage` | infinite | Grafana `usage-per-user` (18 queries) |

## Done-list

1. Telegraf's figures come from Prometheus exporters (node-exporter / cAdvisor or the existing container-exporter); every Grafana panel that used `rpi` shows the same figure from PromQL. Check: each touched dashboard renders without errors (verifier screenshots, at most 5).
2. Activity reads the container figures from Prometheus; its tests and blackbox test pass, its page shows the figures (canary login screenshot).
3. Home Assistant exports through its Prometheus integration, scraped by Prometheus; power and temperature panels show live data. The `recorder.yaml` comment and README name Prometheus. Only after the owner's HA/Zigbee work is finished.
4. `usage`: see Open questions.
5. History: `homeassistant` (1 year) and `rpi` backfilled into Prometheus with `promtool tsdb create-blocks-from openmetrics`; a sample panel shows data from before the cut-over.
6. InfluxDB and Telegraf stopped and removed from compose; a final `influx backup` kept in `~/backups/` (size noted, disk space); the volume deleted only after the backup is checked (yes-first, given 2026-12-23).
7. Docs: grafana README, Activity README, HA README, CUSTOMIZATIONS.md, post-update checks, smoke test, Tech-Radar and Server-Specs entries.
8. RAM and disk writes measured a week after (fastpi-resources dashboard), numbers into this spec.

## Untouched

Prometheus retention (400 days, 60 GB disk space), Alertmanager rules, all other dashboards.

## Decisions

- 2026-12-23 owner: do it (closes the backlog's "worth it?"), after item 21 and after the HA/Zigbee chat is finished; move the history into Prometheus, not a fresh start.

## Open questions

- ❓ `usage` holds events (one point per request, play or listening session, with past timestamps). Prometheus stores samples at scrape time and does not take backdated points, so the per-user graphs cannot move 1:1. Options: ⭐ keep the events in a small SQLite file the collector already could write, Grafana reads it with the SQLite data source plugin · turn them into counters (`requests_total{user}`), losing the per-event times · keep InfluxDB only for `usage` (keeps most of the RAM cost).
