# Telegram only for what needs the owner

Fewer Telegram messages: only what needs a human action now; the rest goes to the 19:00 digest. Details: `Docker/grafana/README.md` "Alert routing", "Audit 2026-11-30".

## What it does now
- Cause of 263 `JobHeartbeatStale` episodes a week: `job_heartbeat.py` judged its own running unit, and timers starting in the same second looked "running". Now it finds its own unit via `/proc/self/cgroup` and waits up to 10 s for running jobs.
- Routing:

| Alert | Goes to |
|---|---|
| `JobHeartbeatStale`, `SystemdUnitFailed`, `JellyfinPopularFailed` | digest |
| `JobHeartbeatStaleLong`, `SystemdUnitFailedLong` (new, after 24 h) | Telegram, once |
| Queue watchdog (beefy): disabled indexers | digest, Telegram after 24 h |
| Queue watchdog (beefy): blocked downloads | one message per app per run, not per episode |

- Telegram message (`tg.message` template): bold summary, collapsed action, one Grafana link (`/alerting/list?search=rule:<name>`). 5 alerts: header `name · 5×`, 3 bullets, "… 5 in total".
- Audit (7 days): 69 Alertmanager sends (5-28/day), watchdog 20 indexer + 27 blocked-download messages; *arr, Seerr, Jellyfin send nothing to Telegram.

## Done-list
- ✅ Heartbeat: no `JobHeartbeatStale*` alert live, `test_job_heartbeat.py` 24 OK
- ✅ Routing: `amtool config routes test` as above, `test_routing.py` 13 OK
- ✅ Template renders for 1 and 5 alerts
- ✅ beefy: `test_queue_watchdog.py` 165 OK
- ✅ README audit table matches the config
- ✋ Grafana link opened behind SSO (verifier could not; format is the documented search syntax)

## Open
- 19:00 digest not shortened (not asked).
- `TowerAwakeLong` etc. unchanged. Template passes descriptions through `safeHtml`: a `<` or `&` in a description can break Telegram HTML (existing rules).
- Full promtool suite takes > 600 s on the Pi: changed rule files tested on their own.

## Decisions
- 2026-11-30 owner (backlog): Telegram only for what needs the owner; digest for the rest.
- 2026-11-30 batch: Long variants page once after 24 h so a stuck failure is not lost.

Commits: fastpi 0a2bd8e cbfa0d7 32bbee7, beefy acd94f5 4f73f14.
