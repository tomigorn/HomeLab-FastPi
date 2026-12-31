# Repo drift: clean up once, then installed copies follow the repo by themselves

Goal: what runs on fastpi and beefy always matches the repo. Today every install step is manual (`install-root-scripts.sh`: "re-run after editing", unit copies, compose recreates), so a forgotten step becomes drift that `RepoDriftPersists` only reports. After this, a repo change is installed automatically and checked; only what cannot be installed safely by itself is reported.

## Today (2026-12-31)

`repo_drift.py`: fastpi 29 items, beefy 13.

| Kind | Example | Cause |
|---|---|---|
| differs from repo | `techstack-resources.service`, beefy `description-scout.service` | repo edited, install step forgotten |
| compose config-hash / image | audiobookshelf (pin 2.39.0), mouse ×5 | compose edited, container not recreated |
| no repo source, ours | tower-update/flash-backup units, git-privacy units, `10-hardening.conf`, `80-forwarding.conf`, `10-require-srv-video.conf`, hdd-spinstate | made by hand on the host |
| no repo source, obsolete | tower-burnin units, ryot-db-backup, `wol@.service`, `jf-intro-hold-once` | leftovers |
| no repo source, stock OS | `20auto-upgrades`, `50unattended-upgrades`, `50raspi`, `raspi-blacklist.conf`, `tmp.conf`, `noclear.conf` | shipped by the OS |

## Done-list

1. Cleanup: every item gets a repo source + installer (ours), is removed after a backup (obsolete), or goes on an accepted list in the repo with the reason (stock OS, checked for local edits). Containers with an old config-hash recreated through `update-project.sh` (download stacks only with empty queues). Check: `repo_drift.py` 0 items on both hosts.
2. `repo-reconcile` timer on both hosts (every 15 min while awake, plus after every `git commit`/`pull` via a path unit on `.git/refs/heads/main`): for each installer (`install-root-scripts.sh`, the unit installers, compose projects) run its `--check`; differs → run the installer, then the project's post-update check; on failure roll back (keep the previous installed copy) and send one Telegram message.
3. Compose drift is not recreated automatically for edge projects (Traefik, Authentik, CrowdSec, AdGuard) or download stacks with jobs in the queue: those are reported once with the exact command; everything else is recreated through `update-project.sh` (which checks and rolls back).
4. "No repo source" stays a report (a file made by hand is never deleted automatically), now with the hint "add it to the repo or the accepted list".
5. Tests first: a fake installer whose `--check` reports drift → reconcile installs and checks; a failing post-update check → rollback + one message; an edge project → reported, not recreated; the accepted list silences exactly its entries.
6. Docs: `_global/scripts/README.md` "Repo drift", CUSTOMIZATIONS rows for the timers, both hosts.

## Untouched

The yes-first list (edge restarts, firewall, deletes) stays manual: the reconcile never restarts the edge or deletes data.

## Decisions

- 2026-12-31 owner: do it now, both hosts; "make sure repo drift can't happen again with automation".
