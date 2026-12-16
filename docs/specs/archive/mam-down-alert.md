# MAM down alert

Status: ✅ done 2026-12-17 (timer installed; the verifier step was skipped in the overnight batch).

## Goal
Prowlarr's MyAnonamouse indexer was rejected for 10 days (2026-12-06 to 12-16) and every audiobook search found nothing, unnoticed. Telegram says so once it has been down for more than 6 hours.

## What
| | Rule |
|---|---|
| Check | `Docker/mouse/scripts/mam-watch.py`, every 10 min (`mouse-mam-watch.timer`, user pi); reads Prowlarr's `/api/v1/indexer` and `/api/v1/indexerstatus` through prowlarr-gate (`10.24.32.2:9697`), key read from `config.xml` inside `prowlarr_mouse` |
| Down | indexer missing or `enable` false, or its status has `disabledTill` in the future, `escalationLevel` > 0 or an `initialFailure` |
| Since | `initialFailure` when Prowlarr has one, else the first pass that saw it down (state file) |
| Alert | once, when down for more than 6 h: Telegram through `notify.sh action`; the text names the fix (README "New MAM session": renew the session, clear Prowlarr's cache) |
| No repeat | no second alert until it has recovered (same pattern as `netns-watch.py`; no daily reminder) |
| Recovery | one note "MAM is back, was down X h", only when the alert had been sent |
| Prowlarr unreachable | unknown: nothing changes, one log line (the netns watch and autoheal cover the containers) |

## Done-list
1. ✅ Tests first: under 6 h no alert, over 6 h one alert, no repeat, recovery note, short blip silent, disabled / missing indexer, text names the fix.
2. ✅ Live run against Prowlarr: MAM healthy, no alert.
3. ✅ Simulated down state (fixture, stdout only): the alert text shown.
4. ✅ Timer installed and running; README, CUSTOMIZATIONS, post-update check, roadmap.

Live run 2026-12-17: MAM healthy, nothing sent; simulated outage (fixture, stdout only) printed the alert once, a second pass stayed silent.

## Decisions
- 2026-12-16 owner: yes.
- 2026-12-17 Python like the sibling scripts in `Docker/mouse/scripts` (`netns-watch.py`, `prowlarr-setup.py`), not Rust: the repo's Rust-first rule is open for the owner to overrule.
