# SSO dashboard: subgroups for Media and Utilities

## Goal
The app list on `sso.holy-grail.ch` groups Media and Utilities into subgroups that clearly still belong to their parent, using the existing `Parent · Child` style (`Downloads · Beefy`). Authentik has no nested groups; the shared prefix plus the dashboard order keeps them together.

## Layout (top to bottom)
| Group | Apps | Change |
|---|---|---|
| Media · TV | Jellyfin, Requests, Report | from Media |
| Media · Audiobooks | Audiobookshelf, Audiobook requests | from Media |
| Media · Music | Music | from Media |
| Media · General | My ratings (was Tracker), Activity, Due dates | from Media; Due dates had no group (owner only) |
| Downloads · Beefy | Bazarr, Prowlarr, Qbittorrent, Radarr, Sabnzbd, Sonarr, VPN status (beefy) | unchanged |
| Downloads · FastPi | Prowlarr, SABnzbd, VPN status (mouse), qBittorrent | unchanged |
| Utilities · Services | AI chat, Nextcloud, WG Chores | from Utilities |
| Utilities · Documentation | Notes, Návody, Tech Stack, Machines | from Utilities; Návody had no group, Machines was Homelab |
| Account | Guide, Admin guide, Avatar picker | unchanged |
| Homelab | AdGuard Home, Cup, Dependency-Track, Grafana, Home Assistant, Portainer, Traefik dashboard, wg-easy (VPN admin) | Machines leaves |
| Testing | Claude mockups, Jellyfin Beta | unchanged |

The 7 helper apps without a group (`*-login`, `*-wake`) stay as they are.

## How
| Part | What |
|---|---|
| Script | `Docker/Authentik/scripts/dashboard-look.py`: group and name per app, group order in its CSS (`data-group-id`: media groups first, then downloads, utilities, account; homelab and testing last) |
| Scope | look fields only (group, name, description, icon, CSS): no flow, stage or policy binding, so not on the yes-first list; each user still sees only the apps they are bound to |
| Wiki | "My ratings" is seen by friends: What's new entry + the affected page (`Docker/Wiki/README.md` "Rules"), `Docker/Wiki/build.sh` |
| Roadmap | new item: problem reports for audiobooks (Report covers TV/films only) |

## Done-list
| # | Item | Verified by |
|---|---|---|
| 1 | Groups, names and order as in the layout | 🟡 groups + names: canary's visible apps per section computed with authentik's policy engine (groups added in a rolled-back transaction) = layout, Due dates hidden, no plain Media/Utilities, nothing ungrouped; order: CSS test + verifier screenshot shows TV, Audiobooks, Music on top and Documentation before Account. Open: owner look at the whole page (the screenshot tool cannot capture the inner scroll) |
| 2 | Each user sees the same apps as before (no access change) | ✅ hash of every app's bindings, provider, launch URL and engine mode identical before/after (47 apps) |
| 3 | Phone width: groups readable, nothing cut off | 🟡 verifier: the captured part (Utilities · Documentation, Account) readable, no overlap; whole page not captured. Open: owner look on the phone |
| 4 | Wiki What's new + page for "My ratings" | ✅ `whats-new.md` 14 Dec entry, `apps/tracker.md` line, wiki tests OK, `build.sh` clean |
| 5 | Script idempotent: a second run changes nothing | ✅ second run: CSS unchanged, no WARN/NOTE |

## Untouched
- Login flow, stages, policy bindings, providers, app slugs and URLs.
- Downloads, Account, Testing groups.

## Decisions
- 2026-12-14: subgroups written `Parent · Child` like `Downloads · Beefy`.
- 2026-12-14: Media → TV (Jellyfin, Requests, Report), Audiobooks, Music, General (owner: "Mine" renamed to "General").
- 2026-12-14: Tracker is renamed "My ratings".
- 2026-12-14: Report stays in TV; audiobook problem reports are a separate roadmap item.
- 2026-12-14: Utilities → Services and Documentation; Tech Stack, Návody and Machines go to Documentation.
- 2026-12-14: Guide and Admin guide stay in Account.
- 2026-12-14: spec OK by the owner.
- 2026-12-14: Due dates and Návody are now managed by `dashboard-look.py` (descriptions "Renewal dates & MAM points", "Step-by-step guides"; Font Awesome icons). The name "My ratings" lives in `provision-tracker-sso.py`, applied as a name-only update.
- 2026-12-14 (owner): every app on a sleeping host shows its wake note. AI chat gets "wakes AI server · ~150 s" (host file: reboot to a healthy stack ~150 s; replace with the waker's real cold-wake figure once measured), Jellyfin Beta gets the Beefy note. A test checks all apps with a beefy, tower or ai-server backend.
