import copy
import itertools
import json
import os
import re
import sys

import drawings
import render


def machine(shape="tower", disks=4, modules=2, **over):
    kinds = ["nvme", "ssd", "ssd", "hdd", "hdd", "hdd"]
    m = {
        "name": "alpha", "role": "test box", "shape": shape, "collected": "2026-01-02",
        "os": "ExampleOS 1", "board": {"make": "ACME", "model": "Board X1"},
        "cpu": {"make": "Example", "model": "CPU 9000", "cores": 4, "threads": 8, "base_ghz": 3.0, "max_ghz": 3.5},
        "ram": {"total_gb": 8 * modules, "modules": [{"make": "Acme", "part": "R8", "size_gb": 8, "type": "DDR4", "speed_mts": 3200}] * modules},
        "graphics": None,
        "disks": [{"make": "Acme", "model": f"Disk {i}", "size": "1 TB", "kind": kinds[i % 6], "link": None, "rpm": None} for i in range(disks)],
        "network": {"make": "Acme", "model": "N1", "speed": "1 Gbit/s"}, "source": "live",
    }
    m.update(over)
    return m


def specs(*machines):
    return {"machines": list(machines)}


def three():
    return specs(machine("sbc", 2, 0, name="one"), machine("tower", name="two"), machine("nas", 1, 2, name="three"))


def test_render_has_three_cards_and_title():
    html = render.render(three())
    assert "<title>Holy Grail · Machines</title>" in html
    assert html.count('class="card"') == 3 and html.count('<h2>') == 3
    assert 'name="viewport"' in html
    assert "<script" not in html and "http://" not in html.replace("http://www.w3.org/2000/svg", "")
    assert "https://" not in html


def test_render_escapes_markup():
    m = machine(board={"make": "A<b>&", "model": "x"}, cpu={"make": "C<i>", "model": "z", "cores": 1, "threads": 1, "base_ghz": None, "max_ghz": None})
    html = render.render(specs(m))
    assert "A&lt;b&gt;&amp;" in html
    assert "A<b>" not in html and "C<i>" not in html


def test_beefy_drawing_draws_every_disk_and_no_label_overlap():
    svg = drawings.draw(machine("tower", disks=5, modules=4))
    assert svg.count('data-part="disk"') == 5
    assert svg.count('data-part="ram"') == 4
    boxes = drawings.label_boxes(svg)
    assert len(boxes) >= 6
    for a, b in itertools.combinations(boxes, 2):
        assert a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1], (a, b)


def test_every_shape_draws_every_part_without_overlap():
    for shape in ("sbc", "tower", "nas"):
        svg = drawings.draw(machine(shape, disks=5, modules=4))
        assert svg.count('data-part="disk"') == 5, shape
        assert svg.count('data-part="ram"') == 4, shape
        boxes = drawings.label_boxes(svg)
        for a, b in itertools.combinations(boxes, 2):
            assert a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1], (shape, a, b)


def test_missing_ram_modules_still_draws_one_chip():
    svg = drawings.draw(machine("sbc", 1, 0))
    assert svg.count('data-part="ram"') == 1


def _no_overlap(svg, what=""):
    for a, b in itertools.combinations(drawings.label_boxes(svg), 2):
        assert a[2] <= b[0] or b[2] <= a[0] or a[3] <= b[1] or b[3] <= a[1], (what, a, b)


def test_attributes_are_escaped():
    bad = 'x"<y'
    m = machine(name=bad, disks=2)
    m["disks"][0]["kind"] = bad
    html = render.render(specs(m))
    assert 'x"<y' not in html
    assert html.count('x&quot;&lt;y') >= 4
    assert 'id="x&quot;&lt;y"' in html


def test_svg_ids_unique_for_similar_names():
    html = render.render(specs(machine(name="a b"), machine(name="a-b"), machine(name="A B")))
    ids = re.findall(r'\bid="([^"]+)"', html)
    assert len(ids) == len(set(ids)), ids


def test_unknown_shape_is_a_clear_error():
    try:
        drawings.draw(machine("toaster"))
    except ValueError as err:
        assert "toaster" in str(err)
    else:
        raise AssertionError("no error")


def test_real_snapshot_has_no_label_overlap():
    p = os.path.join(os.path.dirname(os.path.abspath(__file__)), "data", "specs.json")
    if not os.path.exists(p):
        return
    with open(p, encoding="utf-8") as f:
        real = json.load(f)
    for m in real["machines"]:
        _no_overlap(drawings.draw(m), m["name"])


UNIT = re.compile(r"\d (V|A|W|mm|rpm|[kMG]?Hz|[KMGT]i?B|B|Gb/s|Gbit/s|Mbit/s|MT/s|%|×)(?![A-Za-z0-9])|\S ×\d")


def test_units_never_split_from_their_number():
    m = machine("nas", 3, 2)
    m["disks"][0].update(make="Western Digital", model="WD2002FAEX", size="2 TB", link="SATA 6 Gb/s", encrypted=True)
    m["disks"][1].update(make="Samsung", model="850", size="500 GB", link="SATA 6 Gb/s")
    m["cpu"].update(make="Intel", model="Xeon CPU E5-2673 v4", cores=20, threads=40, base_ghz=2.3, max_ghz=2.3)
    svg = drawings.draw(m)
    html = render.render(specs(m))
    assert not UNIT.search(svg) and not UNIT.search(html)
    assert "500\u00a0GB" in svg and "2.3\u00a0GHz" in svg and "6\u00a0Gb/s" in svg


def test_wrap_breaks_only_between_segments_and_uses_the_width():
    sub = drawings.join("Western Digital WD2002FAEX", "SATA 6 Gb/s", "2 TB", "LUKS2 encrypted")
    lines = drawings.wrap(sub)
    assert len(lines) == 2 and all(len(l) <= drawings.side_chars("nas", "L") for l in lines)
    assert all(l.endswith(("Gb/s", "TB", "encrypted")) and not l.endswith(" ·") for l in lines)
    assert min(drawings.side_chars(sh, "L") for sh in ("sbc", "tower", "nas")) >= 47
    assert min(drawings.side_chars(sh, "R") for sh in ("sbc", "tower", "nas")) >= 48
    assert drawings.wrap(drawings.join("Samsung 850", "SATA 6 Gb/s", "500 GB")) == ["Samsung\u00a0850 · SATA\u00a06\u00a0Gb/s · 500\u00a0GB"]


def test_any_unit_and_times_stay_glued():
    g = drawings.glue("Raspberry Pi 27 W USB-C power supply 5.1 V / 5 A 12 mm 50 % 3 kHz 4 MiB PCIe Gen 3 ×4")
    assert not UNIT.search(g), g
    assert "3\u00a0×4" in g and "27\u00a0W" in g and "5\u00a0A" in g


def test_no_break_inside_parentheses():
    lines = drawings.wrap(drawings.glue("Raspberry Pi Active Cooler (fan + heatsink)"), width=30)
    assert lines == ["Raspberry Pi Active Cooler", "(fan\u00a0+\u00a0heatsink)"]
    lines = drawings.wrap(drawings.glue("Raspberry Pi 27 W USB-C power supply (5.1 V / 5 A)"), width=36)
    assert all(l.count("(") == l.count(")") for l in lines), lines


def test_long_lines_stay_on_one_line_on_wide_side():
    m = machine("tower", 1, 2)
    m["ram"]["modules"] = [{"make": "Corsair", "part": "CMK64GX4M2A2666C16", "size_gb": 32, "type": "DDR4", "speed_mts": 2133}] * 2
    svg = drawings.draw(m)
    assert drawings.ram_sub(m["ram"]).replace("\u00a0", " ") .replace("\u00a0", " ") in svg.replace("\u00a0", " ")


def test_unknown_make_shows_only_the_model():
    assert drawings.make_model("unknown", "BKHD-1338NAS-17") == "BKHD-1338NAS-17"
    assert drawings.make_model(None, "X") == "X"
    assert drawings.make_model("unknown", "") == "unknown"


def test_spec_list_segments_are_unbreakable_spans_with_their_dot():
    dd = render.dd("Broadcom BCM2712 (Arm Cortex-A76)\u00a0· 4C/4T\u00a0· 2.4 GHz")
    assert dd == ('<span class="s">Broadcom BCM2712 (Arm\u00a0Cortex-A76)\u00a0·</span> <span class="s">4C/4T\u00a0·</span> <span class="s">2.4\u00a0GHz</span>'
                  .replace("(Arm\u00a0Cortex-A76)", '<span class="h">(Arm\u00a0Cortex-A76)</span>'))
    assert "inline-block" in render.CSS and "max-width:100%" in render.CSS


def test_svg_is_well_formed_xml():
    import xml.etree.ElementTree as ET
    for shape in ("sbc", "tower", "nas"):
        ET.fromstring(drawings.draw(machine(shape)))


def test_notes_source_is_marked():
    html = render.render(specs(machine(source="notes")))
    assert "(from notes)" in html
    assert "(from notes)" not in render.render(specs(machine()))
    assert "as of 2026-01-02" in html


def test_no_forbidden_fields_rendered():
    m = machine()
    m["serial"] = "SN-SECRET-123"
    m["mac"] = "aa:bb:cc:dd:ee:ff"
    m["disks"][0]["serial"] = "DISKSERIAL9"
    html = render.render(specs(m))
    for bad in ("SN-SECRET-123", "aa:bb:cc", "DISKSERIAL9"):
        assert bad not in html


PARTS = [{"part": "Cooler", "make": "Acme", "model": "Fan 1", "at": "cooler"},
         {"part": "NVMe HAT", "make": "Acme", "model": "HAT 2", "at": "hat"},
         {"part": "Case", "make": "Acme", "model": "Case 3", "at": "case"},
         {"part": "Power", "make": "Acme", "model": "PSU 4", "at": "power"},
         {"part": "Sticker", "model": "Sticker 5"}]


def test_parts_appear_in_spec_list_and_drawing():
    m = machine("sbc", 2, 0, parts=PARTS)
    html = render.render(specs(m))
    dl = html.split('<dl class="spec">', 1)[1]
    for p in PARTS:
        assert f"<dt>{p['part']}</dt>" in dl and f"{p['part']}{(p.get('make', '') + ' ' + p['model']).strip()}" in _p(_t(dl))
    svg = drawings.draw(m, "m0")
    for title in ("COOLER", "NVME HAT", "CASE", "POWER"):
        assert f">{title}<" in svg
    assert ">STICKER<" not in svg
    boxes = drawings.label_boxes(svg)
    assert not any(a[0] < b[2] and b[0] < a[2] and a[1] < b[3] and b[1] < a[3] for a, b in itertools.combinations(boxes, 2))


CPU = {"make": "Intel", "model": "Core i5-11400", "cores": 6, "threads": 12, "base_ghz": 2.6, "max_ghz": 4.4}
CRUCIAL = {"make": "Crucial", "part": "CT8G4SFS832A", "size_gb": 8, "type": "DDR4", "speed_mts": 3200}
EXOS = {"make": "Seagate", "model": "Exos ST30000NM004K", "size": "30 TB", "kind": "hdd", "link": "SATA 6 Gb/s", "rpm": 7200}


def _t(s):
    return re.sub(r"<[^>]+>", "", s)


def _p(s):
    return s.replace(drawings.NB, " ")


def test_display_strings():
    assert _p(drawings.cpu_sub(CPU)) == "Intel Core i5-11400 · 6C/12T · 2.6–4.4 GHz"
    assert _p(drawings.cpu_sub({**CPU, "base_ghz": None, "max_ghz": 2.4})) == "Intel Core i5-11400 · 6C/12T · 2.4 GHz"
    assert _p(drawings.cpu_sub({**CPU, "base_ghz": 2.0, "max_ghz": 2.0})) == "Intel Core i5-11400 · 6C/12T · 2 GHz"
    assert _p(drawings.cpu_sub({**CPU, "make": "unknown", "base_ghz": None, "max_ghz": None})) == "Core i5-11400 · 6C/12T"
    assert _p(drawings.ram_sub({"total_gb": 16, "modules": [CRUCIAL, CRUCIAL]})) == "2× Crucial CT8G4SFS832A · DDR4-3200 · 16 GB"
    assert _p(drawings.ram_sub({"total_gb": 8, "modules": [CRUCIAL]})) == "Crucial CT8G4SFS832A · DDR4-3200 · 8 GB"
    pi = {"make": "Raspberry Pi (on-board)", "part": "LPDDR4X", "size_gb": 8, "type": "LPDDR4X", "speed_mts": 4267}
    assert _p(drawings.ram_sub({"total_gb": 8, "modules": [pi]})) == "Raspberry Pi (on-board) · LPDDR4X-4267 · 8 GB"
    assert _p(drawings.ram_sub({"total_gb": 8, "modules": []})) == "unknown · 8 GB"
    assert _p(drawings.disk_sub(EXOS)) == "Seagate Exos ST30000NM004K · SATA 6 Gb/s · 7200 rpm · 30 TB"
    assert _p(drawings.disk_sub({**EXOS, "link": None, "rpm": None})) == "Seagate Exos ST30000NM004K · 30 TB"
    assert _p(drawings.disk_sub({**EXOS, "make": "unknown"}, each=True)) == "Exos ST30000NM004K · SATA 6 Gb/s · 7200 rpm · 30 TB each"
    assert _p(drawings.net_sub({"make": "Realtek", "model": "RTL8111", "speed": "1 Gbit/s"})) == "Realtek RTL8111 · 1 Gbit/s"
    assert _p(drawings.net_sub({"make": "unknown", "model": "", "speed": None})) == "unknown"
    assert _p(drawings.board_sub({"board": {"make": "Gigabyte", "model": "H510M H V2"}, "graphics": {"make": "Intel", "model": "UHD Graphics 730"}})) == "Gigabyte H510M H V2 · Intel UHD Graphics 730"


def test_spec_list_and_drawing_use_the_same_strings():
    m = machine("tower", 2, 2)
    m["cpu"], m["ram"]["modules"], m["disks"] = CPU, [CRUCIAL, CRUCIAL], [EXOS, EXOS]
    html = render.render(specs(m))
    svg = drawings.draw(m)
    for s in (drawings.cpu_sub(CPU), "2× Crucial CT8G4SFS832A · DDR4-3200 · 16 GB", drawings.net_sub(m["network"])):
        assert e(_p(s)) in _p(_t(html))
    rows = dict(render.spec_rows(m))
    assert rows["CPU"] == drawings.cpu_sub(CPU) and _p(rows["Network"]) == "Acme N1 · 1 Gbit/s"
    assert rows["HDD"] == drawings.disk_sub(EXOS)
    assert "7200 rpm" in _p(_t(html)) and "7200" in svg
    _no_overlap(svg)


def test_legacy_snapshot_still_renders_with_unknown_gaps():
    m = machine("sbc", 1, 1)
    del m["board"], m["cpu"]["make"], m["cpu"]["base_ghz"]
    m["model"], m["network"], m["graphics"] = "Old Board", "1 Gbit/s", "Intel UHD"
    m["cpu"]["model"] = "Old CPU"
    m["ram"]["modules"] = [{"size_gb": 8, "type": "DDR4"}]
    m["disks"] = [{"model": "Old Disk", "size": "1 TB", "kind": "hdd"}]
    html = render.render(specs(m))
    for s in ("Old Board", "Old CPU", "Old Disk · 1 TB", "unknown · DDR4 · 8 GB", "unknown · 1 Gbit/s"):
        assert e(s) in _p(_t(html)), s


e = render.e


def test_merge_parts_by_machine_name():
    s = render.merge_parts(specs(machine("sbc", name="one"), machine("tower", name="two")), {"one": PARTS[:1]})
    assert s["machines"][0]["parts"] == PARTS[:1] and "parts" not in s["machines"][1]

def test_encrypted_disk_and_volume_rows():
    m = {"name": "x", "role": "r", "shape": "tower", "cpu": {"make": "a", "model": "b", "cores": 1, "threads": 1}, "ram": {"total_gb": 1, "modules": []},
         "disks": [{"make": "WD", "model": "X", "size": "2 TB", "kind": "hdd", "link": None, "rpm": None, "encrypted": True}], "luks_files": 1}
    rows = dict(render.spec_rows(m))
    assert "LUKS2 encrypted" in _p(rows["HDD"]) and "Encrypted volume" in rows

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
