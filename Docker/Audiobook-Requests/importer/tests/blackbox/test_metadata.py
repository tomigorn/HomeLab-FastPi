"""Metadata passes (Rust only): field state after an import, a release read by another narrator, a rematch keeps hand edits, catch-up apply
reads back, series cover apply survives a failure half way and the dry run says what apply would do."""
import json
import os
import shlex
import struct
import subprocess
import unittest
import zlib

import harness
from harness import ServiceTest
from test_pipeline import DEST, HASH, WEBHOOK, torrent

FIELDS = ["title", "subtitle", "authors", "narrators", "series", "publishedYear", "publisher", "language", "genres", "tags", "description", "isbn", "asin", "cover"]


def fp(value):
    """fields::fingerprint: FNV-1a 64 of serde_json's compact JSON."""
    h = 0xCBF29CE484222325
    for b in json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode():
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def png(rgb, w=12, h=18):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


def cli(svc, *args):
    return subprocess.run(shlex.split(os.environ["IMPORTER_CMD"]) + list(args), env=svc.env, capture_output=True, text=True, timeout=180)


def state(svc):
    p = svc.data / "metadata.json"
    return json.loads(p.read_text()) if p.exists() else {}


def detail(narrators, publisher="Old", **meta):
    m = {"title": "The Yellow Wallpaper", "subtitle": None, "authors": [{"id": "au1", "name": "Charlotte Perkins Gilman"}], "narrators": narrators,
         "series": [], "publishedYear": "1892", "publisher": publisher, "language": "English", "genres": [], "description": "", "isbn": None, "asin": "B000TEST01"}
    m.update(meta)
    return {"id": "li1", "libraryId": "en", "path": f"/audiobooks/{DEST}", "media": {"coverPath": None, "tags": [], "metadata": m}}


class ImportBase(ServiceTest):
    NARRATOR_OK = None
    STATE = None

    @classmethod
    def prepare(cls, svc):
        (svc.downloads / "x.m4b").write_bytes(b"x")
        svc.qbit.torrents = [torrent(svc, HASH, svc.downloads / "x.m4b")]
        svc.abs.search = {"en": {"book": [{"libraryItem": {"id": "li1", "path": f"/audiobooks/{DEST}"}}]}}
        svc.abs.details = {"li1": detail(["Jill Tanner"])}
        svc.audible.products["B000TEST01"] = {"asin": "B000TEST01", "title": "The Yellow Wallpaper", "authors": [{"name": "Charlotte Perkins Gilman"}],
                                              "narrators": [{"name": "Edition Reader"}], "publisher_name": "New", "language": "english", "format_type": "unabridged"}
        if cls.NARRATOR_OK is not None:
            (svc.data / "narrators.json").write_text(json.dumps({HASH: cls.NARRATOR_OK}))
        if cls.STATE is not None:
            (svc.data / "metadata.json").write_text(json.dumps(cls.STATE))

    def imported(self):
        self.svc.request("POST", "/abr", peer="abr", body=WEBHOOK)
        return self.svc.wait_for(lambda: self.svc.jobs().get(HASH, {}).get("matched") and self.svc.jobs()[HASH], timeout=20, what="matched")


@unittest.skipUnless(harness.AUDIBLE_MOCK, "Rust only")
class FirstMatchRecordsEveryField(ImportBase):
    def test_state_after_import(self):
        self.imported()
        fields = self.svc.wait_for(lambda: state(self.svc).get("items", {}).get("li1", {}).get("fields"), timeout=20, what="state")
        self.assertEqual(sorted(fields), sorted(FIELDS))
        self.assertEqual(fields["narrators"], fp(["Jill Tanner"]))
        self.assertTrue(self.svc.abs.named("POST", "/api/items/li1/match")[0].json()["overrideDetails"])


@unittest.skipUnless(harness.AUDIBLE_MOCK, "Rust only")
class OtherNarratorsRelease(ImportBase):
    NARRATOR_OK = False

    def test_file_narrator_and_cover_kept(self):
        self.imported()
        match = self.svc.abs.named("POST", "/api/items/li1/match")[0].json()
        self.assertEqual((match["overrideCover"], match["overrideDetails"]), (False, True))
        patches = [c.json() for c in self.svc.abs.named("PATCH", "/api/items/li1/media")]
        self.assertEqual(patches, [{"metadata": {"narrators": ["Jill Tanner"]}}])


@unittest.skipUnless(harness.AUDIBLE_MOCK, "Rust only")
class RematchKeepsHandEdits(ImportBase):
    # matched before with the edition's narrator; the narrator was then fixed by hand (Atonement, 2026-12-17)
    STATE = {"items": {"li1": {"at": 1, "source": "audible match after import", "fields": {
        "title": fp("The Yellow Wallpaper"), "narrators": fp(["Edition Reader"]), "publisher": fp("Old"), "publishedYear": fp("1892")}}}}

    def test_only_unchanged_fields_are_replaced(self):
        self.imported()
        self.assertEqual(self.svc.abs.named("POST", "/api/items/li1/match"), [], "no ABS match with overrides on a rematch")
        patch = self.svc.abs.named("PATCH", "/api/items/li1/media")[0].json()
        self.assertEqual(patch["metadata"].get("publisher"), "New")
        self.assertNotIn("narrators", patch["metadata"])
        self.assertEqual(self.svc.abs.details["li1"]["media"]["metadata"]["narrators"], ["Jill Tanner"])
        fields = state(self.svc)["items"]["li1"]["fields"]
        self.assertEqual(fields["narrators"], fp(["Edition Reader"]), "a hand edit never becomes ours")
        self.assertEqual(fields["publisher"], fp("New"))


def catch_up_item(iid, title):
    return {"id": iid, "libraryId": "en", "media": {"duration": 600 * 60, "coverPath": None, "tags": [], "metadata": {
        "title": title, "subtitle": None, "authorName": "Taylor Brown", "narratorName": "Ramiz Monsef", "seriesName": "", "publisher": None,
        "language": "English", "genres": [], "description": "", "publishedYear": None, "isbn": None, "asin": None, "abridged": False}}}


def catch_up_detail(iid, title):
    d = catch_up_item(iid, title)
    d["media"]["metadata"].update({"authors": [{"id": "au", "name": "Taylor Brown"}], "narrators": ["Ramiz Monsef"], "series": []})
    return d


def audible(asin, title, minutes=600, narrator="Ramiz Monsef", fmt="unabridged"):
    return {"asin": asin, "title": title, "authors": [{"name": "Taylor Brown"}], "narrators": [{"name": narrator}], "runtime_length_min": minutes,
            "publisher_name": "Pub", "language": "english", "format_type": fmt, "release_date": "2024-05-01", "publisher_summary": "<p>D</p>"}


class CatchUpBase(ServiceTest):
    IGNORE = set()

    @classmethod
    def prepare(cls, svc):
        svc.abs.items = {"en": [catch_up_item("c1", "Rednecks"), catch_up_item("c2", "Short Book")]}
        svc.abs.details = {"c1": catch_up_detail("c1", "Rednecks"), "c2": catch_up_detail("c2", "Short Book")}
        svc.audible.search = [audible("R1", "Rednecks"), audible("S1", "Short Book", minutes=400), audible("S2", "Short Book", fmt="abridged")]
        svc.abs.patch_ignores = cls.IGNORE


@unittest.skipUnless(harness.AUDIBLE_MOCK, "Rust only")
class CatchUpApply(CatchUpBase):
    def test_dry_run_writes_nothing_apply_fills_and_reads_back(self):
        dry = cli(self.svc, "--catch-up")
        self.assertEqual(dry.returncode, 0, dry.stderr)
        self.assertIn("1 certain, 1 uncertain", dry.stdout)
        self.assertEqual(self.svc.abs.named("PATCH", "/api/items/c1/media"), [])
        out = cli(self.svc, "--catch-up", "--apply")
        self.assertIn("filled", out.stdout)
        patch = self.svc.abs.named("PATCH", "/api/items/c1/media")[0].json()["metadata"]
        self.assertEqual((patch["asin"], patch["publisher"], patch["publishedYear"]), ("R1", "Pub", "2024"))
        self.assertNotIn("title", patch, "never overwrites a filled field")
        self.assertEqual(self.svc.abs.named("PATCH", "/api/items/c2/media"), [], "uncertain: never written")
        self.assertIn("asin", state(self.svc)["items"]["c1"]["fields"])


@unittest.skipUnless(harness.AUDIBLE_MOCK, "Rust only")
class CatchUpReadBackFails(CatchUpBase):
    IGNORE = {"asin"}

    def test_another_asin_is_reported_and_not_recorded(self):
        out = cli(self.svc, "--catch-up", "--apply")
        self.assertIn("not applied: ABS shows ASIN none instead of R1", out.stdout)
        self.assertIn("0 certain, 2 uncertain", out.stdout)
        self.assertNotIn("c1", state(self.svc).get("items", {}))


RED, BLUE = png((200, 20, 20)), png((20, 20, 200))


def volume(iid, n, publisher, title, asin=""):
    return {"id": iid, "libraryId": "en", "path": f"/audiobooks/EN/A/S, Part/0{n} - {title}", "media": {
        "duration": 3600, "coverPath": f"/audiobooks/EN/A/S, Part/0{n} - {title}/cover.jpg", "tags": [], "metadata": {
            "title": title, "authorName": "Taylor Brown", "narratorName": "N", "seriesName": f"S, Part #{n}", "publisher": publisher,
            "language": "English", "asin": asin, "abridged": False}}}


@unittest.skipUnless(harness.AUDIBLE_MOCK, "Rust only")
class SeriesCoverApply(ServiceTest):
    @classmethod
    def prepare(cls, svc):
        vols = [volume("v1", 1, "Penguin Audio", "One"), volume("v2", 2, "Penguin", "Two"), volume("v3", 3, "Transworld", "Three", "OWN3"),
                volume("v4", 4, "Transworld", "Four", "OWN4")]
        svc.abs.items = {"en": vols}
        svc.abs.details = {v["id"]: json.loads(json.dumps(v)) for v in vols}
        svc.abs.series = {"en": [{"name": "S, Part", "books": [{"id": v["id"]} for v in vols]}]}
        svc.abs.covers = {"v1": RED, "v2": RED, "v3": BLUE, "v4": BLUE}
        svc.audible.images = {"red.png": RED}
        img = {"500": f"{svc.audible.url}/img/red.png", "1024": f"{svc.audible.url}/img/red.png"}
        svc.audible.search = [dict(audible("P3", "Three", narrator="N"), publisher_name="Penguin Audio", product_images=img),
                              dict(audible("P4", "Four", narrator="N"), publisher_name="Penguin Audio", product_images=img)]
        for v in vols:
            d = svc.library / v["path"].removeprefix("/audiobooks/")
            d.mkdir(parents=True)
            (d / "cover.jpg").write_bytes(BLUE)
        cover3 = svc.library / "EN/A/S, Part/03 - Three/cover.jpg"
        stamp = f"/audiobooks/EN/A/S, Part/03 - Three/cover.jpg|{cover3.stat().st_size}|{int(cover3.stat().st_mtime)}"
        (svc.data / "metadata.json").write_text(json.dumps({"items": {"v3": {"at": 1, "source": "audible match after import", "fields": {"cover": fp(stamp)}}}}))

    ENV = {}

    def test_dry_run_matches_apply_and_a_failed_step_is_retried(self):
        self.svc.env["AUDIBLE_IMAGES"] = f"{self.svc.audible.url}/img/"
        dry = cli(self.svc, "--series-covers")
        self.assertEqual(dry.returncode, 0, dry.stderr)
        rows = {l.split(" | ")[1]: l for l in dry.stdout.splitlines() if l.startswith("| S, Part |")}
        self.assertIn("would apply", rows["Three"])
        self.assertIn("would be kept: cover never recorded by us", rows["Four"])
        self.assertNotIn("One", rows, "volumes of the line are not listed")
        self.svc.abs.item_scan_status = 500
        first = cli(self.svc, "--series-covers", "--apply")
        self.assertIn("not applied", first.stdout)
        self.assertTrue((self.svc.library / "EN/A/S, Part/03 - Three/series-cover.jpg").exists())
        self.assertEqual(self.svc.abs.named("PATCH", "/api/items/v3/cover"), [])
        self.svc.abs.item_scan_status = 200
        second = cli(self.svc, "--series-covers", "--apply")
        rows = {l.split(" | ")[1]: l for l in second.stdout.splitlines() if l.startswith("| S, Part |")}
        self.assertIn("| applied |", rows["Three"])
        self.assertIn("kept: cover never recorded by us", rows["Four"])
        self.assertEqual(self.svc.abs.details["v3"]["media"]["coverPath"], "/audiobooks/EN/A/S, Part/03 - Three/series-cover.jpg")
        self.assertEqual((self.svc.library / "EN/A/S, Part/03 - Three/cover.jpg").read_bytes(), BLUE, "the edition's own cover stays")
        third = cli(self.svc, "--series-covers")
        self.assertIn("would be kept: the series cover is already applied", third.stdout)


if __name__ == "__main__":
    unittest.main()
