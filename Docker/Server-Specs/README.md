# Server-Specs

Blueprint page of fastpi, beefy and tower (hardware only: no serials, MACs, IPs or firmware versions), and the hardware inventory ("Inventory" below).

- **URL:** https://specs.holy-grail.ch (Holy Grail SSO, any logged-in user)
- **Server:** one `caddy:alpine` container serving `www/` read-only, uid 65052

## Refresh the snapshot

```bash
cd ~/Projects/Docker/Server-Specs && python3 collect.py && python3 render.py
```

Every part shows make + model, plus speed where it applies (`Make Model · speed · size`); an unreadable make shows `unknown`. No restart needed. beefy and tower are read over `beefy-direct` / `tower-direct` (never woken); an asleep host keeps its previous entry and date.

## Files

| File | Purpose |
|---|---|
| `collect.py` | reads the hardware into `data/specs.json` (gitignored); tower is seeded from notes in `notes_tower` (make, model, speeds) while asleep |
| `parts.json` | parts no tool can read (case, cooler, HAT, power), per machine, each `{part, make, model, at}`; `at` (fastpi: `cooler`, `hat`, `case`, `power`) puts a label on the drawing, without `at` only the spec list. Edit, then `python3 render.py` |
| `render.py`, `drawings.py` | builds `www/index.html` (gitignored) with inline SVG |
| `inventory.toml`, `inventory.py` | hardware inventory (below) |
| `test_collect.py`, `test_render.py`, `test_inventory.py` | `python3 test_*.py` |
| `docker-compose.yaml`, `Caddyfile` | the static server |
| `../Traefik/traefik/dynamic/server-specs.yml` | route: TLS, rate limit, headers with strict CSP (no scripts) |

## Inventory

Every device with purchase data, as a private notes page (`notes.holy-grail.ch/hardware-inventory/`).

| Part | What |
|---|---|
| `inventory.toml` | public: model, size, SMART when last read, purchase date, price (CHF), shop, warranty end, location; fields in the file header. **No serials or MACs**: the loader refuses them |
| `~/notes/data/hardware-serials.toml` | private notes repo: `[<id>]` with `serial`, `mac` |
| Page | `Notes/gen-pages.sh` runs `inventory.py md --serials …` on every notes build; empty owner fields show ✋ and a "For the owner" list |
| Warranty | a dated `warranty_end` needs `warranty-<id>` in `../Due-Dates/due-dates.toml` |

| Command | What |
|---|---|
| `python3 inventory.py md [--serials FILE]` | prints the page |
| `python3 inventory.py check` | validates, compares the warranties with due-dates.toml |
| `python3 inventory.py due` | prints the missing `[[due]]` blocks to paste |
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
