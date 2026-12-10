import datetime as dt
import sys
import tomllib
from pathlib import Path

import inventory as inv

HERE = Path(__file__).resolve().parent
PRIVATE_SERIALS = Path("/home/pi/notes/data/hardware-serials.toml")

SOURCE = """
[[item]]
id = "alpha-board"
host = "alpha"
category = "board"
name = "Mainboard"
make = "ACME"
model = "Board X1"
purchased = 2025-01-31
price = 120.5
shop = "Digitec"
warranty_end = 2027-01-31
location = "rack"

[[item]]
id = "alpha-ssd"
host = "alpha"
category = "disk"
name = "SSD"
make = "Acme"
model = "Fast 1TB"
size = "1 TB"
smart = "PASSED, 1% used"
smart_read = 2026-12-04

[[item]]
id = "plug-alpha"
host = "home"
category = "plug"
name = "Smart plug alpha"
warranty_end = "none"
"""

SERIALS = """
[alpha-ssd]
serial = "SN-123"

[plug-alpha]
mac = "AA:BB"
"""

DUE = """
[[due]]
id = "warranty-alpha-board"
title = "Mainboard warranty"
kind = "warranty"
date = 2027-01-31
"""


def raises(fn, text):
    try:
        fn()
    except ValueError as e:
        assert text in str(e), f"{text!r} not in {e}"
        return
    raise AssertionError("no ValueError")


def items():
    return inv.load_inventory(SOURCE)


def test_loads_items():
    got = items()
    assert [i["id"] for i in got] == ["alpha-board", "alpha-ssd", "plug-alpha"]
    assert got[0]["purchased"] == dt.date(2025, 1, 31)


def test_refuses_serial_field():
    raises(lambda: inv.load_inventory(SOURCE.replace('size = "1 TB"', 'serial = "SN-123"')), "private serials file")


def test_refuses_other_identifiers():
    for key in ("mac", "serial_number", "uuid"):
        raises(lambda: inv.load_inventory(SOURCE.replace('size = "1 TB"', f'{key} = "x"')), "private serials file")


def test_refuses_unknown_field():
    raises(lambda: inv.load_inventory(SOURCE.replace('size = "1 TB"', 'colour = "red"')), "unknown field colour")


def test_refuses_duplicate_id():
    raises(lambda: inv.load_inventory(SOURCE + '\n[[item]]\nid = "alpha-ssd"\nhost = "alpha"\ncategory = "disk"\nname = "x"\n'), "duplicate id")


def test_refuses_unknown_category():
    raises(lambda: inv.load_inventory(SOURCE.replace('category = "board"', 'category = "toaster"')), "category")


def test_gpu_is_a_part():
    items = inv.load_inventory(SOURCE.replace('category = "board"', 'category = "gpu"'))
    assert "| alpha | Mainboard | ACME Board X1 |" in inv.markdown(items, {}, dt.date(2026, 12, 4))


def test_refuses_quoted_date():
    raises(lambda: inv.load_inventory(SOURCE.replace("purchased = 2025-01-31", 'purchased = "2025-01-31"')), "TOML date")


def test_refuses_bad_price():
    raises(lambda: inv.load_inventory(SOURCE.replace("price = 120.5", 'price = "120"')), "price")


def test_warranty_none_allowed_other_strings_not():
    assert items()[2]["warranty_end"] == "none"
    raises(lambda: inv.load_inventory(SOURCE.replace('warranty_end = "none"', 'warranty_end = "2 years"')), "warranty_end")


def test_serials_join_by_id():
    s = inv.load_serials(SERIALS, {i["id"] for i in items()})
    assert s["alpha-ssd"]["serial"] == "SN-123" and s["plug-alpha"]["mac"] == "AA:BB"


def test_serials_unknown_id_refused():
    raises(lambda: inv.load_serials('[ghost]\nserial = "x"\n', {"alpha-ssd"}), "ghost")


def test_serials_unknown_field_refused():
    raises(lambda: inv.load_serials('[alpha-ssd]\nprice = 3\n', {"alpha-ssd"}), "unknown field price")


def test_page_shows_serials_only_when_joined():
    page = inv.markdown(items(), inv.load_serials(SERIALS, {i["id"] for i in items()}), dt.date(2026, 12, 4))
    assert "SN-123" in page and "AA:BB" in page
    bare = inv.markdown(items(), {}, dt.date(2026, 12, 4))
    assert "SN-123" not in bare


def test_page_marks_owner_fields():
    page = inv.markdown(items(), {}, dt.date(2026, 12, 4))
    ssd_row = next(line for line in page.splitlines() if "Fast 1TB" in line)
    assert ssd_row.count("✋") == 5, ssd_row
    board_row = next(line for line in page.splitlines() if "Board X1" in line)
    assert "✋" not in board_row and "120.50" in board_row and "2027-01-31" in board_row


def test_page_owner_list_counts_missing():
    page = inv.markdown(items(), {}, dt.date(2026, 12, 4))
    assert "## ✋ For the owner" in page
    assert "Fast 1TB" in page.split("## ✋ For the owner")[1]
    assert "Board X1" not in page.split("## ✋ For the owner")[1]


def test_page_sections():
    page = inv.markdown(items(), {}, dt.date(2026, 12, 4))
    hosts, rest = page.split("## Disks")
    assert "Board X1" in hosts and "Fast 1TB" in rest and "Smart plug alpha" in rest.split("## Plugs")[1]


def test_page_shows_notes_and_disk_item():
    src = SOURCE.replace('size = "1 TB"', 'size = "1 TB"\nnotes = "OEM drive"')
    page = inv.markdown(inv.load_inventory(src), {}, dt.date(2026, 12, 4))
    row = next(line for line in page.splitlines() if "Fast 1TB" in line)
    assert "SSD — OEM drive" in row


def test_page_escapes_pipes():
    src = SOURCE.replace('model = "Board X1"', 'model = "A | B"')
    assert "A \\| B" in inv.markdown(inv.load_inventory(src), {}, dt.date(2026, 12, 4))


def test_due_check_matches():
    assert inv.check_due(items(), tomllib.loads(DUE)["due"]) == []


def test_due_check_missing_and_mismatch():
    probs = inv.check_due(items(), [])
    assert any("warranty-alpha-board" in p and "missing" in p for p in probs)
    probs = inv.check_due(items(), tomllib.loads(DUE.replace("2027-01-31", "2027-02-01"))["due"])
    assert any("2027-01-31" in p for p in probs)


def test_due_check_orphan_warranty():
    extra = DUE + '\n[[due]]\nid = "warranty-ghost"\ntitle = "x"\nkind = "warranty"\ndate = 2030-01-01\n'
    assert any("warranty-ghost" in p for p in inv.check_due(items(), tomllib.loads(extra)["due"]))


def test_due_blocks_for_missing():
    text = inv.due_blocks(items(), [])
    entry = tomllib.loads(text)["due"][0]
    assert entry["id"] == "warranty-alpha-board" and entry["kind"] == "warranty" and entry["date"] == dt.date(2027, 1, 31)
    assert inv.due_blocks(items(), tomllib.loads(DUE)["due"]) == ""


def test_real_inventory_loads_and_matches_due_dates():
    real = inv.load_inventory((HERE / "inventory.toml").read_text())
    due = tomllib.loads((HERE.parent / "Due-Dates" / "due-dates.toml").read_text())["due"]
    assert inv.check_due(real, due) == []


def test_real_inventory_holds_no_private_serial():
    text = (HERE / "inventory.toml").read_text()
    if not PRIVATE_SERIALS.exists():
        print("  skip: no private serials file on this host")
        return
    for fields in tomllib.loads(PRIVATE_SERIALS.read_text()).values():
        for value in fields.values():
            assert value not in text, "a private serial or MAC is in the public inventory"


if __name__ == "__main__":
    import traceback
    fns = [(n, f) for n, f in sorted(globals().items()) if n.startswith("test_") and callable(f)]
    bad = 0
    for n, f in fns:
        try:
            f()
        except Exception:  # noqa: BLE001
            bad += 1
            print(f"FAIL {n}")
            traceback.print_exc()
    print(f"\n{len(fns) - bad}/{len(fns)} passed")
    sys.exit(1 if bad else 0)
