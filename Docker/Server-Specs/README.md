# Server-Specs

Blueprint page of fastpi, beefy, tower and ai-server (hardware only: no serials, MACs, IPs or firmware versions), and the hardware inventory ("Inventory" below).

- **URL:** https://specs.holy-grail.ch (Holy Grail SSO, any logged-in user)
- **Server:** one `caddy:alpine` container serving `www/` read-only, uid 65052

## Refresh the snapshot

```bash
cd ~/Projects/Docker/Server-Specs && python3 collect.py && python3 render.py
```

Every part shows make + model, plus speed where it applies (`Make Model · speed · size`); an unreadable make shows `unknown`. Spaces inside a value (`500 GB`, `6 Gb/s`) are no-break spaces: labels wrap only between ` · ` segments, at the column width (`CHARS` in `drawings.py`); the post-update check `specs.units-unbroken` fails on a normal space between number and unit. No restart needed. beefy, tower and ai-server are read over `beefy-direct` / `tower-direct` / `ai-server-direct` (never woken); an asleep host keeps its previous entry and date. A disk with a LUKS volume on it shows `LUKS2 encrypted`; a LUKS volume in a file (ai-server chat data) shows as an `Encrypted volume` row (`###luks` section of `collect.py`).

## Files

| File | Purpose |
|---|---|
| `collect.py` | reads the hardware into `data/specs.json` (gitignored); tower is seeded from notes in `notes_tower` while asleep; `KNOWN_BOARDS` names boards whose DMI says only `Default string` (tower: BKHD-1338NAS-17) |
| `parts.json` | parts no tool can read (case, cooler, HAT, power), per machine, each `{part, make, model, at}`; `at` (fastpi: `cooler`, `hat`, `case`, `power`) puts a label on the drawing, without `at` only the spec list. Edit, then `python3 render.py` |
| `render.py`, `drawings.py` | builds `www/index.html` (gitignored) with inline SVG |
| `inventory.toml`, `inventory/` | hardware inventory (below); `inventory/` is the Rust tool, installed as `/usr/local/bin/inventory` |
| `test_collect.py`, `test_render.py` | `python3 test_*.py`; inventory: `docker build inventory` (cargo test gates the build) |
| `docker-compose.yaml`, `Caddyfile` | the static server |
| `../Traefik/traefik/dynamic/server-specs.yml` | route: TLS, rate limit, headers with strict CSP (no scripts) |

## Inventory

Every device with purchase data, as a private notes page (`notes.holy-grail.ch/hardware-inventory/`).

| Part | What |
|---|---|
| `inventory.toml` | public: model, size, SMART when last read, purchase date, price (CHF), shop, warranty end, location; fields in the file header. **No serials or MACs**: the loader refuses them |
| `~/notes/data/hardware-serials.toml` | private notes repo: `[<id>]` with `serial`, `mac` |
| Page | `Notes/gen-pages.sh` runs `inventory md --serials …` on every notes build; empty owner fields show ✋ and a "For the owner" list |
| Warranty | a dated `warranty_end` needs `warranty-<id>` in the due dates source (`/var/lib/due-dates/due-dates.toml`, `DUE_DATES_TOML`; add it with `due-dates edit`) |

| Command | What |
|---|---|
| `inventory md [--serials FILE]` | prints the page |
| `inventory check` | validates, compares the warranties with the due dates source |
| `inventory due` | prints the missing `[[due]]` blocks to paste (`due-dates edit`) |
| `docker build --target bin --output type=local,dest=inventory/bin inventory && sudo install -m 0755 inventory/bin/inventory /usr/local/bin/` | install after a change (env `INVENTORY_TOML`, default this folder's `inventory.toml`) |
| `~/Projects/Docker/Notes/build.sh` | publishes an edit now (the notes build watches only `~/notes/docs`) |

## Wiring

```
Internet → Cloudflare Tunnel (route specs.holy-grail.ch → https://192.168.1.2:443, No TLS Verify)
  → Traefik router server-specs (authentik@file, default-rate-limit, server-specs-secure-headers)
  → http://server-specs:80
```

| Piece | Where |
|---|---|
| Cloudflare route | dashboard: Tunnel `fastpi` → published application routes |
| Traefik file | `../Traefik/traefik/dynamic/server-specs.yml` |
| Authentik provider + application | `../Authentik/scripts/` (no group binding) |

## Deploy

```bash
docker compose up -d
```

## Recovery when Authentik is down

Same as `../Claude-Mockups/README.md`: read `www/index.html` directly on the server, or add a temporary Traefik router without `authentik@file`, then undo it.

## Resource split of the AI models
Per model (VRAM, RAM, CPU, GPU cores, speed): not on this page, see the ai-server README "Resource split" (`~/HomeLab-AI-Server/README.md`) and the radar item `llama-cpp` (stack.holy-grail.ch).
