# Server specs page — design

## Intent
A private, very static web page that shows the hardware of the owner's three homelab machines — fastpi, beefy, tower — each as a blueprint-style schematic drawing with labelled parts. Any logged-in Holy Grail (Authentik) user may view it. Update 2026-10-24 (owner): the public repos already document the hardware and stay as they are, history included ("we can keep it public and all, but the website is accessible to authentik logged in users only"). The collected snapshot and generated page are still gitignored (generated files), but committing hardware words is not a failure any more.

## Goals
- One page, three machine cards, style **A "Blueprint"** (owner's pick from the mockup `https://claude-mockups.holy-grail.ch/server-specs-style/`, option A): dark-blue grid paper, white line drawing of the machine, leader lines from parts to labels (CPU, RAM, board, boot disk, other disks, PSU/power, network; whatever the machine has).
- Each machine drawn in its own shape: fastpi = Raspberry Pi 5 board with its NVMe and the two USB HDDs; beefy = micro-ATX tower (as in the mockup); tower = small NAS box with the Celeron N5105 board.
- Specs come from the machines, not typed by hand: a collector script reads them (`lscpu`, `/proc/device-tree/model`, `free`, `lsblk`, `dmidecode`, `lspci`, `lsusb`).
- Snapshot: the owner reruns the collector by hand when hardware changes (owner's choice: no schedule).
- Phone-friendly (the owner reads on the phone): cards stack, drawings scale, labels stay readable.

## Non-goals
- No live metrics, no uptime, no health — that's Grafana.
- No CMS, no framework, no database, no JavaScript needed for content.

## Anti-goals (failure even if it works)
- Serial numbers, MACs, firmware/BIOS versions or IPs on the page at all (not needed; they only help an attacker).
- Waking beefy or tower just to read specs.
- A public route without the login.

## Constraints and decisions
| Topic | Decision | Who |
|---|---|---|
| Stack | static HTML + inline SVG served by `caddy:alpine` (like Claude-Mockups), non-root (dedicated uid from the map in `Docker/_global/docs/container-hardening.md`), `cap_drop: ALL` (+ `NET_BIND_SERVICE` only if needed), `no-new-privileges`, `read_only`, mem limit | Claude (owner asked "what would you use", accepted no WordPress) |
| Project | `Docker/Server-Specs` with the 4 standard files per `/home/pi/Projects/CLAUDE.md` (sectioned compose, `.env.example`, `.env`, `.gitignore`), row in `Docker/_global/checklist.md` with ❌/❌ | repo rules |
| Hostname | `specs.holy-grail.ch` | Claude's call (owner may rename) |
| Access | any logged-in Holy Grail user: Traefik router with `authentik@file` (+ the usual secure headers), an outpost companion router for `/outpost.goauthentik.io/` like `Traefik/traefik/dynamic/claude-mockups.yml`. Authentik proxy provider (forward auth, single app) + application, NO group binding. Provisioned by a new idempotent script `Docker/Authentik/scripts/provision-specs-sso.py` following `provision-tracker-sso.py`'s `proxy()` (copy flows from `radarr-proxy`, `set_oauth_defaults()`, add to embedded outpost). App gets an icon/tile on the Holy Grail dashboard. | owner ("any normal user of authentik") |
| Cloudflare | published route `specs.holy-grail.ch → https://192.168.1.2:443`, No TLS Verify — **owner by hand** (dashboard-managed tunnel; Cloudflare changes need the owner) | owner |
| Generated files | collector writes `data/specs.json` (gitignored), generator renders `www/index.html` (gitignored). Per-machine SVG drawings may be hand-drawn and committed (owner: repos may stay public). Tests use invented hardware. | owner (relaxed) |
| beefy/tower access | read via the non-waking aliases `beefy-direct` / `tower-direct`; asleep → keep that machine's previous data and say so on the run output; the page shows "as of <date>" per machine | Claude's call |
| First tower data | tower may be asleep at build time: if so, seed from its notes (Celeron N5105, 16 GB = 2× 8 GB DDR4-3200, WD 6 TB, rest unknown) in the gitignored data file, marked so the next awake run replaces it | Claude's call |
| Fields shown | role line (e.g. "media server"), CPU (model, cores/threads), RAM (total, modules), board/model, graphics if any, disks (model + size + role), network speed, OS name. Hidden: serials, MACs, firmware/BIOS versions, IPs, kernel versions | Claude's call |
| Look | grid colours and type as the mockup; light/dark is the blueprint itself (one look); page title "Holy Grail · Machines" | Claude's call |

## Left to the builder
- Exact SVG drawings per machine (keep the mockup's line style), label layout that never overlaps text (the mockup had one leader line through a label — avoid), wrap/stack on narrow screens.
- Generator language (Python stdlib is enough), template mechanism, test design (generator renders invented data correctly; a test that fails if a committed file contains anything from the real `data/specs.json`, e.g. a pre-commit-style check or test reading the local data when present).
- Collector details per host (sudo for dmidecode; beefy via `sudo`), how roles of disks are named (from config, gitignored if it contains models).
- uid choice from the free list.

## Done when
- `https://specs.holy-grail.ch` without login → redirect to sso; after login (any user) → the page with three blueprint cards, readable on a phone.
- `data/` and `www/` are gitignored; no serials/MACs/IPs/firmware versions on the page.
- smoke test (`Docker/_global/scripts/smoke-test.sh`) extended with the new route (302 to sso unauthenticated) and green; Traefik log clean.
- README: how to refresh the snapshot (one command), how it's wired, recovery.

## Builder-check answers (Claude's calls)
- Drawings: one hand-drawn base shape per machine (Pi 5 board / micro-ATX tower / NAS box), part counts (disks, RAM modules) drawn from the data so a new disk shows up.
- Authentik: a new separate proxy provider + application on the embedded outpost (no flow/stage/binding change); applied live and verified with `Docker/Authentik/scripts/canary-verify.sh`; Traefik log checked after the dynamic file lands.
- Collector runs on fastpi; beefy via `beefy-direct` (exists, non-waking, added 2026-10-24) with `sudo -n`; tower via `tower-direct`, Unraid may lack dmidecode/lspci → fall back to `/sys/class/dmi/id` + `lsblk`; asleep/failed host keeps its previous data.
- Dashboard tile = the Authentik application in the Holy Grail library (icon via `fetch-app-icons.sh`/`dashboard-look.py` pattern).
- Files: generator writes world-readable files, mounted `:ro` into the non-root Caddy container.
