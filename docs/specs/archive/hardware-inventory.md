# Hardware inventory

Status: ✅ built 2026-12-04 (batch); purchase data is ✋ for the owner.
Files: `Docker/Server-Specs/inventory.toml`, `inventory.py`, `test_inventory.py`; `Docker/Notes/gen-pages.sh`, `build.sh`; private `~/notes/data/hardware-serials.toml`; page `notes.holy-grail.ch/hardware-inventory/`.

## What it does
- One public TOML of every device: hosts, parts, disks (model, size, SMART when last read), plugs, router, spares; owner fields purchase date, price (CHF), shop, warranty end, location.
- Serials and MACs only in the private notes repo, joined by id; the loader refuses `serial`, `mac`, `uuid`, … and any unknown field.
- `gen-pages.sh` renders the page on every notes build (gitignored there); empty owner fields show ✋ plus a "For the owner" list.
- A dated `warranty_end` must have `warranty-<id>` in `Due-Dates/due-dates.toml`: `inventory.py check` and the tests fail otherwise, `inventory.py due` prints the block.

## Done-list
- ✅ Tests first: 24 in `test_inventory.py` (serial field refused, private serials not in the public file, warranty match), gen-pages 3 new checks, build-rerun covers the new generated page
- ✅ Public TOML filled read-only: fastpi (`/proc/cpuinfo`, lsblk, smartctl), beefy (dmidecode, lsblk, smartctl `-n standby`), tower (woken, same reads), myStrom `/info`, notes and memory for spares and parts
- ✅ fastpi purchase dates, prices and shops from the owner's record in `Specs/specs.md` (2026-07-03), plus the Zigbee dongle, sensors and NVMe heatsink listed there
- ✅ Private serials file, page in nav (Servers and homelab) and chapter row
- ✅ Due-dates warranty section points to the inventory
- ✋ Owner: purchase date, price, shop, warranty end, location for every row; models of beefy PSU, case, cooler, tower PSU and case make; switch, APs, UPS, accessories

## Decisions
- 2026-12-04 owner: own TOML + generated page, no Homebox, no SSO change; prices may be public, serials never.
- 2026-12-04 batch: Python, not Rust: the page generators here (`due_dates.py`, `collect.py`, `render.py`) are Python with built-in `tomllib`, and fastpi has no host Rust toolchain for `gen-pages.sh`.
- 2026-12-04 batch: lives in `Server-Specs` (hardware facts already there), not a new Docker project (no container).
- 2026-12-04 batch: the page is generated and gitignored like the other generated notes pages; the serials file is committed in the notes repo.
- 2026-12-04 batch: MACs count as private identifiers; no IPs or firmware versions in the public file (Server-Specs rule).
