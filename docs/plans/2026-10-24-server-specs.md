# Server Specs Page Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A static page at `https://specs.holy-grail.ch`, behind Holy Grail SSO for any logged-in user, showing fastpi, beefy and tower as blueprint drawings with labelled parts.

**Architecture:** On fastpi, `collect.py` reads each machine's hardware (beefy and tower over the non-waking ssh aliases) into the gitignored `data/specs.json`. `render.py` turns that into the gitignored `www/index.html`, with inline SVG drawings from `drawings.py`. A non-root `caddy:alpine` container serves `www/`. Traefik routes the hostname with `authentik@file`, and a new Authentik proxy provider and application, with no group binding, gate it.

**Tech Stack:** Python 3 stdlib (collector, renderer, tests run as `python3 test_*.py` with a runner block at the END like `Server/4-Security-Monitoring/test_security_scan.py`), inline SVG, Caddy, Traefik v3 file provider, Authentik `ak shell` script.

**Spec:** `/home/pi/Projects/docs/superpowers/specs/2026-10-24-server-specs-design.md`. Style reference, option A only: `/home/pi/Projects/Docker/Claude-Mockups/www/server-specs-style/index.html`.

## Global Constraints
- Rules: `/home/pi/reports/2026-10-24/agent-rules.md`, `/home/pi/Projects/CLAUDE.md` (4 standard files, sectioned compose with banners, checklist row `❌`/`❌`), `/home/pi/.claude/CLAUDE.md` Code/Docs/Git sections.
- Project dir `Docker/Server-Specs`, `COMPOSE_PROJECT_NAME=server-specs`, container `server-specs`, uid/gid **65052** (next free in `Docker/_global/docs/container-hardening.md`; add the row and move "Free" to 65053+).
- Container: `caddy:alpine` pinned to the tag Claude-Mockups uses, `user: "65052:65052"`, `read_only: true`, tmpfs `/tmp`, `cap_drop: [ALL]`, `cap_add: [NET_BIND_SERVICE]` (binds :80), `no-new-privileges`, `mem_limit: 64m`, network `traefik_proxy` only (external), `www/` mounted `:ro`.
- Hostname `specs.holy-grail.ch`. Page title "Holy Grail · Machines".
- Never on the page: serial numbers, MACs, IPs, firmware/BIOS versions, kernel versions.
- Never wake beefy/tower: use `beefy-direct` / `tower-direct` (exist in `~/.ssh/config`), `ConnectTimeout=5`, `BatchMode=yes`. An unreachable host keeps its previous entry in `specs.json`.
- `data/` and `www/` gitignored (keep folders with `.gitkeep`).
- Commit prefixes: `Server-Specs: …`, `Traefik: …`, `Authentik: …`, `Global: …`. Signed one-liners, no push.

## Review Focus
1. **Host asleep on refresh:** running the collector with beefy or tower asleep must keep that host's old entry, with its old `collected` date, and exit 0 with a "kept previous" note. → test `test_merge_keeps_previous_when_host_unreachable` (Task 1).
2. **Missing tools on tower (Unraid: no dmidecode/lspci):** the collector falls back to `/sys/class/dmi/id/board_{vendor,name}` and still records CPU/RAM/disks. → test `test_parse_board_falls_back_to_sysfs` (Task 1).
3. **More parts than the drawing has slots** (e.g. 5 disks, 4 RAM modules): the drawing still shows every part, and labels never overlap. → test `test_beefy_drawing_draws_every_disk_and_no_label_overlap` (Task 2).
4. **HTML injection via hardware strings** (a model name containing `<` or `&`): rendered escaped. → test `test_render_escapes_markup` (Task 2).
5. **Phone width:** the cards stack and the SVG scales, with no horizontal page scroll at 390 px. → Task 3 Chromium screenshot check.

---

### Task 1: Collector

**Files:**
- Create: `Docker/Server-Specs/collect.py`, `Docker/Server-Specs/test_collect.py`

**Interfaces:**
- Produces: `data/specs.json` = `{"machines": [Machine, ...]}` in the order fastpi, beefy, tower. `Machine` = `{"name": str, "role": str, "shape": "sbc"|"tower"|"nas", "collected": "YYYY-MM-DD", "os": str, "model": str, "cpu": {"model": str, "cores": int, "threads": int, "max_ghz": float|None}, "ram": {"total_gb": int, "modules": [{"size_gb": int, "type": str}]}, "graphics": str|None, "disks": [{"model": str, "size": str, "kind": "nvme"|"ssd"|"hdd"|"usb-hdd"}], "network": str|None, "source": "live"|"notes"}`.
- Pure functions (tested): `parse_lscpu(text: str) -> dict`, `parse_free_gb(text: str) -> int`, `parse_lsblk(text: str) -> list[dict]` (`lsblk -d -b -o NAME,SIZE,MODEL,TRAN,ROTA -J` JSON; drop loop/zram/flash <64 GB on tower), `parse_dmidecode_memory(text: str) -> list[dict]`, `parse_board(dmi: str|None, sysfs_vendor: str|None, sysfs_name: str|None, dt_model: str|None) -> str`, `merge(previous: dict, fresh: dict[str, Machine|None]) -> dict`.
- Static per-host config inside `collect.py`: `HOSTS = [("fastpi", None, "sbc", "edge, SSO, DNS, VPN"), ("beefy", "beefy-direct", "tower", "media server"), ("tower", "tower-direct", "nas", "NAS")]`.
- CLI: `python3 collect.py` writes `data/specs.json` (mode 644) and prints one line per host: `fastpi: live` / `beefy: kept previous (asleep)`.

- [ ] **Step 1: Write the failing tests** with invented outputs (e.g. "Example CPU 9000", "ACME Board X1") covering: lscpu cores/threads/max MHz → `max_ghz` 2.4; `free -b` → GB rounded; lsblk JSON → kinds (TRAN `nvme` → nvme, `usb` → usb-hdd, ROTA 0 → ssd, else hdd) and human sizes ("8 TB", "512 GB"); dmidecode memory skips "No Module Installed"; `test_parse_board_falls_back_to_sysfs` (dmi None → "Vendor Name" from sysfs; Pi → device-tree model); `test_merge_keeps_previous_when_host_unreachable` (fresh `{"beefy": None}` keeps previous beefy incl. its `collected`); output never contains keys `serial`, `mac`, `ip`, `bios`.
- [ ] **Step 2: Run** `cd Docker/Server-Specs && python3 test_collect.py`. Expected: failures (module missing).
- [ ] **Step 3: Implement** `collect.py`. Remote commands go in one ssh call per host (`sudo -n dmidecode -t memory`, `sudo -n dmidecode -s baseboard-manufacturer/-product-name` with `|| true`, `cat /sys/class/dmi/id/board_vendor board_name 2>/dev/null`, `lscpu`, `free -b`, `lsblk -d -b -o NAME,SIZE,MODEL,TRAN,ROTA -J`, `lspci 2>/dev/null | grep -i vga`, `ethtool`-free network speed from `/sys/class/net/<default-route-iface>/speed`, `. /etc/os-release; echo $PRETTY_NAME`). Separate sections with marker lines. Seed: if `data/specs.json` lacks tower and tower is asleep, write tower from notes with `"source": "notes"`: Intel Celeron N5105 4C/4T, 16 GB (2× 8 GB DDR4), board "Celeron N5105 board", disk "WD Red 6 TB (SMR)" hdd, os "Unraid OS".
- [ ] **Step 4: Run tests** → all pass. Then run for real: `python3 collect.py`. Expected: fastpi live; beefy/tower live or kept/notes. Check `data/specs.json` has 3 machines and no serial/MAC/IP strings (`grep -E '([0-9a-f]{2}:){5}|192\.168' data/specs.json` → nothing).
- [ ] **Step 5: Commit** `collect.py`, `test_collect.py`: `Server-Specs: hardware collector with non-waking ssh and kept snapshots`.

### Task 2: Renderer and drawings

**Files:**
- Create: `Docker/Server-Specs/render.py`, `Docker/Server-Specs/drawings.py`, `Docker/Server-Specs/test_render.py`

**Interfaces:**
- Consumes: `specs.json` schema from Task 1.
- Produces: `drawings.draw(machine: dict) -> str` (one `<svg viewBox="0 0 1000 H">` string; dispatches on `shape` to `draw_sbc`, `draw_tower`, `draw_nas`), `drawings.label_boxes(svg: str) -> list[tuple[float, float, float, float]]` (test helper: bounding boxes of `<text>` elements, estimated as monospace 0.6 em per char), `render.render(specs: dict) -> str` (full HTML), CLI `python3 render.py` reads `data/specs.json` and writes `www/index.html` (644).
- Look: copy mockup option A exactly. Colours `#173d73` background, grid patterns `#2f5b9a`/`#3d6db3`, lines `#e8f1ff`, leaders `#9cc3ff`, sub-labels `#b9d4ff`, monospace. Labels sit left/right of the drawing at fixed slot rows, and leader lines run from the part to the label's underline, never through text.
- Shapes: `sbc` = Pi-5-style board top view (SoC, RAM chip, M.2 HAT/NVMe, USB/Ethernet ports, external USB disks drawn beside it, one per disk); `tower` = mATX side view as in the mockup (cooler, RAM sticks one per module, NVMe, PSU, drive bays one per SATA disk); `nas` = small box (board with CPU, RAM sticks, drive bays one per disk). Card header: name, role, `os`, "as of <collected>" plus "(from notes)" when `source == "notes"`.
- Page: `<title>Holy Grail · Machines</title>`, viewport meta, cards stacked full width (max 1100 px), body background `#0f2647`, no external resources (no CDN), no JavaScript.

- [ ] **Step 1: Write failing tests:** `test_render_has_three_cards_and_title`; `test_render_escapes_markup` (model `A<b>&` → `A&lt;b&gt;&amp;`); `test_beefy_drawing_draws_every_disk_and_no_label_overlap` (tower shape with 5 disks and 4 modules: 5 bay rects marked `data-part="disk"`, 4 `data-part="ram"`, no two `label_boxes` intersect); `test_notes_source_is_marked`; `test_no_forbidden_fields_rendered` (input carrying a `serial` key never shows it).
- [ ] **Step 2: Run** `python3 test_render.py`. Expected: failures.
- [ ] **Step 3: Implement** `drawings.py` and `render.py` (escape every data string with `html.escape`).
- [ ] **Step 4: Run tests** → pass. Then `python3 render.py` → `www/index.html`. Screenshot it at 1100×3000 and at 390×4000 (`chromium --headless=new --no-sandbox --hide-scrollbars --window-size=… --screenshot=… file://…`) and look at both: three blueprint cards, labels readable, no overlap, no sideways scroll on the phone shot.
- [ ] **Step 5: Commit** `render.py`, `drawings.py`, `test_render.py`: `Server-Specs: blueprint renderer, one drawing per machine shape`.

### Task 3: Stack, route, docs

**Files:**
- Create: `Docker/Server-Specs/{docker-compose.yaml,Caddyfile,.env.example,.gitignore,README.md}`, `Docker/Server-Specs/data/.gitkeep`, `Docker/Server-Specs/www/.gitkeep`, `Docker/Traefik/traefik/dynamic/server-specs.yml`
- Modify: `Docker/_global/checklist.md` (new row, `❌` Reviewed and Deployed, other columns empty), `Docker/_global/docs/container-hardening.md` (uid row 65052, Free list), `Docker/_global/scripts/smoke-test.sh` (container in the expected-running list; `check "server-specs -> sso"` like line 127 for `specs.holy-grail.ch`)

**Interfaces:**
- Consumes: `www/index.html` from Task 2.
- Produces: container `server-specs` on `traefik_proxy` serving `:80`; Traefik routers `server-specs-outpost` (priority 10, `/outpost.goauthentik.io/` → `authentik@file`) and `server-specs` (priority 1, middlewares `authentik@file`, `default-rate-limit@file`, own secure-headers middleware with a strict CSP `default-src 'none'; style-src 'unsafe-inline'; img-src 'self' data:`, since there are no scripts and no CDN), certResolver `cloudflare`.

- [ ] **Step 1: Write the stack files** following Claude-Mockups' compose and Caddyfile (Caddyfile: `:80 { root * /srv; file_server }`, no browse; `XDG_*_HOME=/tmp`). `.gitignore` per the repo sample, plus `/data/*`, `/www/*`, with `!.gitkeep`. Run `docker compose config -q`.
- [ ] **Step 2: Start it:** `docker compose up -d`. Verify container healthy/running as 65052 (`/proc/<pid>/status` Uid line), `docker exec server-specs wget -qO- localhost:80 | grep -c 'Holy Grail · Machines'` → ≥1.
- [ ] **Step 3: Add the Traefik dynamic file**, then check `docker logs --since 1m traefik 2>&1 | grep -i error` → nothing about server-specs. `curl -sk -o /dev/null -w '%{http_code} %{redirect_url}' --resolve specs.holy-grail.ch:443:192.168.1.2 https://specs.holy-grail.ch/` → a redirect towards sso or the outpost (the full SSO redirect only works after Task 4).
- [ ] **Step 4: README** (short, tables/commands): what it is, URL, refresh snapshot = `cd Docker/Server-Specs && python3 collect.py && python3 render.py` (no restart needed), wiring (Cloudflare route, Traefik file, Authentik script), recovery when Authentik is down (same as Claude-Mockups README). Checklist row, hardening row, smoke-test lines.
- [ ] **Step 5: Run** `Docker/_global/scripts/smoke-test.sh`. The new sso check may fail until Task 4; everything else stays green.
- [ ] **Step 6: Commit** in chunks: `Server-Specs: static blueprint site behind Caddy, non-root read-only` (stack + README), `Traefik: specs.holy-grail.ch route behind Authentik`, `Global: checklist, uid map and smoke test for Server-Specs`.

### Task 4: Authentik app and end-to-end check

**Files:**
- Create: `Docker/Authentik/scripts/provision-specs-sso.py`
- Modify: `Docker/Authentik/README.md` (one row/line in the admin-SSO list), `Docker/Server-Specs/README.md` (wiring)

**Interfaces:**
- Produces: proxy provider `server-specs-proxy` (forward auth single application, external host `https://specs.holy-grail.ch`, flows copied from `radarr-proxy`, `set_oauth_defaults()`, added to "authentik Embedded Outpost"), application slug `server-specs`, name "Machines", launch URL `https://specs.holy-grail.ch`, NO `PolicyBinding` (any logged-in user), icon following `dashboard-look.py` / `fetch-app-icons.sh` conventions (if that needs a network fetch, use a simple local SVG icon).

- [ ] **Step 1: Write the script** after `provision-tracker-sso.py`'s `proxy()` (idempotent `update_or_create`). Print `PROVIDER ok`, `APP ok`, `OUTPOST ok`.
- [ ] **Step 2: Apply:** `cd Docker/Authentik && docker compose exec -T server ak shell < scripts/provision-specs-sso.py`. Expected the three ok lines. Run it a second time: same output, no duplicates.
- [ ] **Step 3: Verify the SSO still works:** `bash Docker/Authentik/scripts/canary-verify.sh` → `SSO_VERIFY_OK`. If it fails: delete the new application and provider (script with `--remove` or ak shell), re-run canary, page via `Docker/_global/scripts/oob-alert.sh` if canary still fails.
- [ ] **Step 4: Verify the route:** `curl -sk -o /dev/null -w '%{redirect_url}' --resolve specs.holy-grail.ch:443:192.168.1.2 https://specs.holy-grail.ch/` starts with `https://sso.holy-grail.ch/application/o/authorize/`. Public path (once the owner added the Cloudflare route): `curl -s -o /dev/null -w '%{http_code}' https://specs.holy-grail.ch/` → 302. If the public route isn't there yet, note it as the owner's by-hand step.
- [ ] **Step 5: Smoke test** → all green, including `server-specs -> sso`.
- [ ] **Step 6: Commit** `Authentik: provider and app for specs.holy-grail.ch, any logged-in user`, plus README updates.
