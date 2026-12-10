#!/usr/bin/env python3
"""Hardware inventory (README.md "Inventory"): inventory.toml (public, no serials) joined with the private serials file into one Markdown page.
Usage: inventory.py md [--serials FILE]   prints the page (serial column only with FILE)
       inventory.py check                 validates inventory.toml and its warranty entries in ../Due-Dates/due-dates.toml
       inventory.py due                   prints the [[due]] blocks still missing in due-dates.toml"""
import datetime as dt
import sys
import tomllib
from pathlib import Path

HERE = Path(__file__).resolve().parent
SOURCE = HERE / "inventory.toml"
DUE_DATES = HERE.parent / "Due-Dates" / "due-dates.toml"

CATEGORIES = ("board", "cpu", "gpu", "ram", "disk", "cooler", "case", "psu", "hat", "nic", "plug", "router", "switch", "ap", "ups", "accessory")
EDGE = ("plug", "router", "switch", "ap", "ups", "accessory")
TEXT = ("id", "host", "category", "name", "make", "model", "size", "facts", "smart", "shop", "location", "notes", "open")
DATES = ("purchased", "smart_read")
FIELDS = TEXT + DATES + ("price", "warranty_end")
REQUIRED = ("id", "host", "category", "name")
OWNER = (("purchased", "purchased"), ("price", "price"), ("shop", "shop"), ("warranty_end", "warranty end"), ("location", "location"))
OWNER_HEAD = ["Purchased", "Price (CHF)", "Shop", "Warranty end", "Location"]
PRIVATE = ("serial", "mac", "uuid", "imei", "sn", "wwn")
SERIAL_FIELDS = ("serial", "mac")


def _private(key):
    k = key.lower()
    return any(k == p or k.startswith(p + "_") or k.endswith("_" + p) for p in PRIVATE)


def load_inventory(text):
    try:
        entries = tomllib.loads(text).get("item", [])
    except tomllib.TOMLDecodeError as e:
        raise ValueError(f"invalid TOML: {e}") from e
    seen = set()
    for e in entries:
        name = e.get("id")
        for key in e:
            if _private(key):
                raise ValueError(f"item {name!r}: {key} belongs in the private serials file, never in the public inventory")
            if key not in FIELDS:
                raise ValueError(f"item {name!r}: unknown field {key}")
        for key in REQUIRED:
            if not isinstance(e.get(key), str) or not e[key]:
                raise ValueError(f"item {name!r}: needs {', '.join(REQUIRED)}")
        if name in seen:
            raise ValueError(f"item {name!r}: duplicate id")
        seen.add(name)
        if e["category"] not in CATEGORIES:
            raise ValueError(f"item {name!r}: category must be one of {', '.join(CATEGORIES)}")
        for key in TEXT:
            if key in e and not isinstance(e[key], str):
                raise ValueError(f"item {name!r}: {key} must be text")
        for key in DATES:
            if key in e and not isinstance(e[key], dt.date):
                raise ValueError(f"item {name!r}: {key} must be a TOML date (YYYY-MM-DD, no quotes)")
        if "price" in e and (isinstance(e["price"], bool) or not isinstance(e["price"], (int, float)) or e["price"] < 0):
            raise ValueError(f"item {name!r}: price must be a number (CHF)")
        if "warranty_end" in e and not (isinstance(e["warranty_end"], dt.date) or e["warranty_end"] == "none"):
            raise ValueError(f"item {name!r}: warranty_end must be a TOML date or \"none\"")
    return entries


def load_serials(text, ids):
    try:
        data = tomllib.loads(text)
    except tomllib.TOMLDecodeError as e:
        raise ValueError(f"serials file: invalid TOML: {e}") from e
    for name, fields in data.items():
        if name not in ids:
            raise ValueError(f"serials file: {name} is no id in inventory.toml")
        if not isinstance(fields, dict):
            raise ValueError(f"serials file: [{name}] must be a table")
        for key, value in fields.items():
            if key not in SERIAL_FIELDS:
                raise ValueError(f"serials file: [{name}] unknown field {key}")
            if not isinstance(value, str):
                raise ValueError(f"serials file: [{name}] {key} must be text")
    return data


def cell(value):
    return str(value).replace("|", "\\|").replace("\n", " ")


def owner_cells(e):
    out = []
    for key, _ in OWNER:
        v = e.get(key)
        if v is None or v == "":
            out.append("✋")
        elif key == "price":
            out.append(f"{v:.2f}")
        else:
            out.append(cell(v))
    return out


def make_model(e):
    text = " ".join(x for x in (e.get("make", ""), e.get("model", "")) if x)
    return cell(text) if text else "✋"


def private_cell(serials, e):
    s = serials.get(e["id"], {})
    return cell(" · ".join(s[k] for k in SERIAL_FIELDS if s.get(k))) or "-"


def table(rows, head, serials):
    cols = head + (["Serial / MAC"] if serials else []) + OWNER_HEAD
    lines = ["| " + " | ".join(cols) + " |", "|" + "---|" * len(cols)]
    for e, cells in rows:
        extra = [private_cell(serials, e)] if serials else []
        lines.append("| " + " | ".join(cells + extra + owner_cells(e)) + " |")
    return "\n".join(lines)


def facts_cell(e):
    return cell("; ".join(x for x in (e.get("facts", ""), e.get("notes", "")) if x)) or "-"


def item_cell(e):
    return cell(" — ".join(x for x in (e["name"], e.get("notes", "")) if x))


def smart_cell(e):
    if not e.get("smart"):
        return "-"
    return cell(e["smart"]) + (f" ({e['smart_read']})" if e.get("smart_read") else "")


def markdown(items, serials, today):
    parts_ = [(e, [cell(e["host"]), cell(e["name"]), make_model(e), facts_cell(e)]) for e in items if e["category"] not in EDGE + ("disk",)]
    disks = [(e, [cell(e["host"]), item_cell(e), make_model(e), cell(e.get("size", "")) or "✋", smart_cell(e)]) for e in items if e["category"] == "disk"]
    edge = [(e, [cell(e["name"]), make_model(e), facts_cell(e)]) for e in items if e["category"] in EDGE]
    out = [
        "# Hardware inventory",
        "",
        f"Generated on every notes build ({today}) from fastpi `Docker/Server-Specs/inventory.toml` (public, no serials) and `~/notes/data/hardware-serials.toml` (private). Edit those, not this page.",
        "",
        "✋ = only the owner knows it (receipt, shop account, shelf). Size = disk space. SMART = health when last read, no history. Warranty ends also feed the due dates (`kind = \"warranty\"`).",
        "",
        "## Hosts and parts",
        "",
        table(parts_, ["Host", "Item", "Make and model", "Facts"], serials),
        "",
        "## Disks",
        "",
        table(disks, ["Host", "Item", "Make and model", "Size", "SMART (read)"], serials),
        "",
        "## Plugs, network, power, accessories",
        "",
        table(edge, ["Item", "Make and model", "Facts"], serials),
        "",
        "## ✋ For the owner",
        "",
    ]
    todo = []
    for e in items:
        missing = [label for key, label in OWNER if e.get(key) in (None, "")]
        what = [", ".join(missing)] if missing else []
        if e.get("open"):
            what.append(e["open"])
        if what:
            mm = " ".join(x for x in (e.get("make", ""), e.get("model", "")) if x)
            model = f" ({mm})" if mm else ""
            todo.append(f"- **{e['host']}: {e['name']}**{model}: {'; '.join(what)}")
    out += todo or ["Nothing open."]
    return "\n".join(out) + "\n"


def due_id(e):
    return f"warranty-{e['id']}"


def check_due(items, due):
    problems = []
    by_id = {d.get("id"): d for d in due}
    wanted = {due_id(e): e for e in items if isinstance(e.get("warranty_end"), dt.date)}
    for did, e in wanted.items():
        d = by_id.get(did)
        if d is None:
            problems.append(f"{did}: missing in due-dates.toml (warranty_end {e['warranty_end']}; `inventory.py due` prints it)")
        elif d.get("kind") != "warranty" or d.get("date") != e["warranty_end"]:
            problems.append(f"{did}: due-dates.toml must have kind = \"warranty\" and date = {e['warranty_end']}")
    for d in due:
        if d.get("kind") == "warranty" and d.get("id") not in wanted:
            problems.append(f"{d.get('id')}: warranty in due-dates.toml without a dated warranty_end in inventory.toml")
    return problems


def due_blocks(items, due):
    have = {d.get("id") for d in due}
    blocks = []
    for e in items:
        if isinstance(e.get("warranty_end"), dt.date) and due_id(e) not in have:
            title = " ".join(x for x in (e["host"], e["name"], e.get("model", "")) if x)
            bought = f"bought {e['purchased']}" if e.get("purchased") else "purchase date open"
            shop = f" at {e['shop']}" if e.get("shop") else ""
            blocks.append(f'[[due]]\nid = "{due_id(e)}"\ntitle = "Warranty: {title}"\nkind = "warranty"\ndate = {e["warranty_end"]}\nnotes = "{bought}{shop}; inventory id {e["id"]}"\n')
    return "\n".join(blocks)


def main(argv):
    items = load_inventory(SOURCE.read_text())
    if argv[:1] == ["md"]:
        serials = {}
        if argv[1:2] == ["--serials"] and len(argv) > 2:
            path = Path(argv[2])
            if path.exists():
                serials = load_serials(path.read_text(), {e["id"] for e in items})
        sys.stdout.write(markdown(items, serials, dt.date.today()))
        return 0
    due = tomllib.loads(DUE_DATES.read_text()).get("due", [])
    if argv == ["check"]:
        problems = check_due(items, due)
        for p in problems:
            print(p, file=sys.stderr)
        if not problems:
            print(f"ok: {len(items)} items, warranties match due-dates.toml")
        return 1 if problems else 0
    if argv == ["due"]:
        sys.stdout.write(due_blocks(items, due))
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except ValueError as e:
        print(f"inventory.py: {e}", file=sys.stderr)
        sys.exit(1)
