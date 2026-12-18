#!/usr/bin/env python3
"""Tests for the custom CSS in dashboard-look.py. python3 test_dashboard_look.py"""
import ast
import os
import re
import unittest
from pathlib import Path

SOURCE = (Path(__file__).resolve().parent / "dashboard-look.py").read_text()
CSS = next(ast.literal_eval(n.value) for n in ast.parse(SOURCE).body
           if isinstance(n, ast.Assign) and getattr(n.targets[0], "id", "") == "CUSTOM_CSS")


class PhoneScrolling(unittest.TestCase):
    def test_app_area_uses_the_visible_height(self):
        rule = re.search(r"\.pf-c-drawer__main\s*\{([^}]*)\}", CSS)
        self.assertIsNotNone(rule)
        self.assertIn("min-height: calc(100dvh - 76px) !important", rule.group(1))
        self.assertIn("max-height: calc(100dvh - 76px) !important", rule.group(1))


class Sections(unittest.TestCase):
    def test_activity_has_section_description_and_icon(self):
        m = re.search(r'"activity":\s*\("([^"]+)",\s*"([^"]+)",\s*"(fa://[\w-]+)"\)', SOURCE)
        self.assertIsNotNone(m)
        self.assertEqual(m.group(1), "Media · General")

    def test_tech_radar_has_section_description_and_icon(self):
        m = re.search(r'"tech-radar":\s*\("([^"]+)",\s*"([^"]+)",\s*"(fa://[\w-]+)"\)', SOURCE)
        self.assertIsNotNone(m)
        self.assertEqual(m.groups(), ("Utilities · Documentation", "My tech stack", "fa://fa-layer-group"))

    def test_wiki_admin_has_section_description_and_icon(self):
        m = re.search(r'"wiki-admin":\s*\("(\w+)",\s*"([^"]+)",\s*"(fa://[\w-]+)"\)', SOURCE)
        self.assertIsNotNone(m)
        self.assertEqual(m.groups(), ("Account", "Admin guide", "fa://fa-user-shield"))

    def test_cve_feeds_are_homelab_tiles_with_icons(self):
        for slug, desc, icon in (("cve", "CVE lookup & watchlist", "fa://fa-bug"),
                                 ("news", "Security news & releases", "fa://fa-rss")):
            m = re.search(rf'"{slug}":\s*\("(\w+)",\s*"([^"]+)",\s*"(fa://[\w-]+)"\)', SOURCE)
            self.assertIsNotNone(m, slug)
            self.assertEqual(m.groups(), ("Homelab", desc, icon))

    def test_nextcloud_is_a_utility(self):
        self.assertEqual(section("nextcloud"), "Utilities · Services")

    def test_wg_chores_is_a_utility_with_its_app_icon(self):
        m = re.search(r'"wg-chores":\s*\("([^"]+)",\s*"([^"]+)",\s*None\)', SOURCE)
        self.assertIsNotNone(m)
        self.assertEqual(m.groups(), ("Utilities · Services", "Shared household chores"))
        icon = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "icons", "wg-chores.svg")
        self.assertTrue(os.path.exists(icon))
        self.assertIn("#2a55c5", open(icon).read())

    def test_report_tile_has_own_icon_and_a_short_description(self):
        m = re.search(r'"report":\s*\("([^"]+)",\s*"([^"]+)"\s*\+\s*BEEFY,\s*None\)', SOURCE)
        self.assertIsNotNone(m)
        self.assertEqual(m.groups(), ("Media · TV", "Report a broken film"))
        icon = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "icons", "report.svg")
        svg = open(icon).read()
        self.assertIn('viewBox="0 0 192 192"', svg)
        self.assertIn("<circle", svg)
        self.assertNotIn("rx=", svg)

    def test_testing_section_holds_beta_and_mockups_and_sorts_last(self):
        for slug in ("jellyfin-beta", "claude-mockups"):
            self.assertEqual(re.search(rf'"{slug}":\s*\("(\w+)"', SOURCE).group(1), "Testing", slug)
        self.assertIn("order: 99", rule(r'\[part="app-list"\] \[data-group-id="homelab"\]'))
        self.assertIn("order: 100", rule(r'\[part="app-list"\] \[data-group-id="testing"\]'))

    def test_report_app_is_named_report(self):
        prov = (Path(__file__).resolve().parent / "provision-report-sso.py").read_text()
        self.assertRegex(prov, r'SLUG, NAME, PROVIDER, HOST = "report", "Report", ')


class Subgroups(unittest.TestCase):
    """Spec docs/specs/sso-dashboard-subgroups.md: Media and Utilities split into Parent · Child sections."""

    LAYOUT = {
        "Media · TV": ["jellyfin", "requests", "report"],
        "Media · Audiobooks": ["audiobookshelf", "books"],
        "Media · Music": ["music"],
        "Media · General": ["tracker", "activity", "due-dates"],
        "Utilities · Services": ["ai", "nextcloud", "wg-chores"],
        "Utilities · Documentation": ["notes", "navod", "tech-radar", "server-specs"],
        "Account": ["wiki", "wiki-admin", "avatar-picker"],
    }

    def test_apps_sit_in_their_subgroup(self):
        for group, slugs in self.LAYOUT.items():
            for slug in slugs:
                self.assertEqual(section(slug), group, slug)

    def test_no_app_left_in_the_plain_parent(self):
        for parent in ("Media", "Utilities"):
            self.assertNotRegex(SOURCE, rf'":\s*\("{parent}",', parent)

    def test_section_order(self):
        ids = ["media-tv", "media-audiobooks", "media-music", "media-general", "downloads", "utilities-services",
               "utilities-documentation", "account", "homelab", "testing"]
        orders = []
        for gid in ids:
            sel = r'\[part="app-list"\] \[data-group-id\^?="' + re.escape(gid) + r'"\]'
            m = re.search(r"order:\s*(-?\d+)", rule(sel))
            self.assertIsNotNone(m, gid)
            orders.append(int(m.group(1)))
        self.assertEqual(orders, sorted(orders))
        self.assertEqual(len(set(orders)), len(orders))

    def test_every_app_on_a_sleeping_host_has_its_wake_note(self):
        # backends on beefy, tower, ai-server per Docker/Traefik/traefik/dynamic (2026-12-14)
        hosts = {"BEEFY": ["jellyfin", "jellyfin-beta", "requests", "tracker", "report", "radarr", "sonarr", "prowlarr",
                           "sabnzbd", "qbittorrent", "bazarr", "vpn-status-beefy", "dt"],
                 "TOWER": ["nextcloud"], "AI_SERVER": ["ai"]}
        for const, slugs in hosts.items():
            for slug in slugs:
                self.assertIsNotNone(re.search(rf'"{re.escape(slug)}":\s*\("[^"]+",\s*"[^"]+"\s*\+\s*{const},', SOURCE), slug)

    def test_ai_chat_has_the_ai_server_wake_note(self):
        self.assertRegex(SOURCE, r'AI_SERVER = "\\nwakes AI server · ~150 s"')
        self.assertRegex(SOURCE, r'"ai":\s*\("Utilities · Services",\s*"AI chat, local model"\s*\+\s*AI_SERVER,')

    def test_tracker_is_named_my_ratings(self):
        prov = (Path(__file__).resolve().parent / "provision-tracker-sso.py").read_text()
        self.assertIn('app_for("tracker", "My ratings", ', prov)


def section(slug):
    m = re.search(rf'"{re.escape(slug)}":\s*\("([^"]+)"', SOURCE)
    return m.group(1) if m else None


def rule(selector_regex):
    m = re.search(selector_regex + r"\s*\{([^}]*)\}", CSS)
    return m.group(1) if m else ""


class Icons(unittest.TestCase):
    def test_every_app_without_a_literal_icon_has_an_icon_source(self):
        here = Path(__file__).resolve().parent
        apps = next(n.value for n in ast.parse(SOURCE).body
                    if isinstance(n, ast.Assign) and getattr(n.targets[0], "id", None) == "APPS")
        fetched = set(re.findall(r'^\s*"([a-z0-9-]+):[a-z0-9-]+"$', (here / "fetch-app-icons.sh").read_text(), re.M))
        bundled = {f.stem for f in (here.parent / "icons").glob("*.svg")}
        for key, value in zip(apps.keys, apps.values):
            slug = ast.literal_eval(key)
            if isinstance(value.elts[2], ast.Constant) and value.elts[2].value is None:
                with self.subTest(slug=slug):
                    self.assertIn(slug, fetched | bundled)


class StickyHeader(unittest.TestCase):
    HEADER = r'\n\.pf-c-page__main:has\(> main \[part="app-list"\]\) > \.pf-c-page__header'

    def test_header_sticks_to_the_top_of_the_scrolling_list(self):
        body = rule(self.HEADER)
        self.assertIn("position: sticky", body)
        self.assertIn("top: calc(-1 * var(--hg-head-scroll))", body)
        self.assertIn("height: calc(var(--hg-head-height) + var(--hg-head-gap))", body)
        self.assertRegex(body, r"background: #fff")

    def test_dark_header_is_the_fixed_navy_page_background(self):
        body = rule(r':host\(\[theme="dark"\]\) \.pf-c-page__main:has\(> main \[part="app-list"\]\) > \.pf-c-page__header')
        self.assertIn("linear-gradient(180deg, #0b1628, #0a1220 60%, #080d18) fixed", body)

    def test_stock_overflow_hidden_no_longer_traps_sticky(self):
        self.assertIn("overflow: clip", rule(r'\n\.pf-c-page__main:has\(> main \[part="app-list"\]\)'))

    def test_phone_title_scrolls_away_search_stays(self):
        self.assertEqual(re.findall(r"--hg-head-scroll: (\d+)px", CSS), ["0", "39"])

    def test_header_heights_per_layout(self):
        heights = re.findall(r"--hg-head-height: (\d+)px", CSS)
        self.assertEqual(heights, ["76", "88", "83"])

    def test_header_is_above_the_vpn_veil_and_badge(self):
        js = (Path(__file__).resolve().parent.parent / "custom-templates" / "holy-grail" / "vpn-tiles.js").read_text()
        tiles = max(int(z) for z in re.findall(r"\.hg-vpn-(?:veil|badge)\{[^}]*z-index:(\d+)", js))
        header = int(re.search(r"z-index: (\d+)", rule(self.HEADER)).group(1))
        self.assertGreater(header, tiles)


class CaptionFits(unittest.TestCase):
    """The tile caption is a fixed two-line box (2.4rem, ~22 characters per line): a wake note takes line 2."""
    @classmethod
    def setUpClass(cls):
        ns = {}
        for n in ast.parse(SOURCE).body:
            if isinstance(n, ast.Assign) and getattr(n.targets[0], "id", "") in ("BEEFY", "TOWER", "AI_SERVER", "APPS"):
                exec(compile(ast.Module([n], []), "dashboard-look.py", "exec"), ns)
        cls.apps = ns["APPS"]

    def test_description_with_a_wake_note_is_one_line(self):
        for slug, (_, desc, _icon) in self.apps.items():
            lines = desc.split("\n")
            if len(lines) > 1:
                self.assertLessEqual(len(lines[0]), 24, f"{slug}: {lines[0]!r}")

    def test_description_is_short(self):
        for slug, (_, desc, _icon) in self.apps.items():
            self.assertLessEqual(len(desc.split("\n")[0]), 30, f"{slug}: {desc!r}")


class Paused(unittest.TestCase):
    def test_paused_apps_are_declared_once_and_still_listed(self):
        paused = next(ast.literal_eval(n.value) for n in ast.parse(SOURCE).body
                      if isinstance(n, ast.Assign) and getattr(n.targets[0], "id", "") == "PAUSED")
        self.assertEqual(paused, {"cve", "news"})
        self.assertIn('"cve":', SOURCE)

    def test_post_update_check_skips_paused_apps(self):
        sh = (Path(__file__).resolve().parents[2] / "_global" / "post-update.d" / "Authentik.sh").read_text()
        self.assertIn('"PAUSED"', sh)
        self.assertIn("PAUSED", sh.split('out("apps"')[0])


if __name__ == "__main__":
    unittest.main(verbosity=1)
