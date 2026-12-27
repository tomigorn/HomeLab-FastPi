#!/usr/bin/env python3
"""Tests for ../tags/: the tag rules (tags.conf), feature events from a roadmap's git history, and the MkDocs hook.
Usage: python3 tests/test_tags.py"""
import atexit
import shutil
import pathlib
import subprocess
import sys
import tempfile
import types
import unittest

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tags"))
import features  # noqa: E402
import tags  # noqa: E402

CONF = """# tag | match | pattern
AI server | repo | ai-server
AI server | word | \\bai\\b|llm
Video streaming | word | jellyfin|subtitle
Downloads | word | download|sonarr
Claude & batches | path | claude/*
Hosts & hardware | word | beefy|disk
"""


class Rules(unittest.TestCase):
    def setUp(self):
        self.rules = tags.parse(CONF)

    def test_path_word_repo(self):
        self.assertEqual(tags.tags_for(self.rules, path="claude/reports/2026-12-17.md", title="Batch report"), ["Claude & batches"])
        self.assertEqual(tags.tags_for(self.rules, title="Jellyfin subtitles on the TV"), ["Video streaming"])
        self.assertEqual(tags.tags_for(self.rules, repo="ai-server", title="Idle auto-off"), ["AI server"])

    def test_words_are_whole_case_free_and_ordered_by_conf(self):
        self.assertEqual(tags.tags_for(self.rules, title="Sonarr download on beefy, AI rows in Jellyfin"), ["AI server", "Video streaming", "Downloads"])
        self.assertEqual(tags.tags_for(self.rules, title="Email domain"), [])

    def test_at_most_three(self):
        self.assertEqual(len(tags.tags_for(self.rules, title="AI jellyfin download beefy")), 3)

    def test_bad_lines_fail_loudly(self):
        for bad in ("Tag | colour | x", "Tag | word", "Tag | word | (unclosed"):
            with self.assertRaises(ValueError):
                tags.parse(bad)

    def test_slug(self):
        # same ids as the Material tags page writes: "&" dropped, every space a hyphen
        self.assertEqual(tags.slug("Audiobooks & music"), "audiobooks--music")
        self.assertEqual(tags.slug("AI server"), "ai-server")


def repo_with(history):
    d = tempfile.mkdtemp()
    atexit.register(shutil.rmtree, d, True)
    run = lambda *a, **kw: subprocess.run(["git", "-C", d, "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", *a], check=True, capture_output=True, **kw)
    run("init", "-q")
    pathlib.Path(d, "docs").mkdir()
    for date, text in history:
        pathlib.Path(d, "docs", "roadmap.md").write_text(text)
        run("add", "-A")
        env = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.com", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.com",
               "GIT_AUTHOR_DATE": f"{date}T12:00:00", "GIT_COMMITTER_DATE": f"{date}T12:00:00", "PATH": "/usr/bin:/bin"}
        run("commit", "-q", "-m", "x", env=env)
    return d


class Features(unittest.TestCase):
    def test_list_and_table_lines_new_and_status_changes(self):
        d = repo_with([
            ("2026-12-01", "# Roadmap\n\n## Media\n- 📋 Chapters for series → [spec](specs/chapters.md)\n"),
            ("2026-12-03", "# Roadmap\n\n## Media\n- 🔨 Chapters for series → [spec](specs/chapters.md) (built)\n- 📋 Bug reports on report.holy-grail.ch: general problems\n"),
            ("2026-12-04", "# Roadmap\n\n## Media\n- 🔨 Chapters for series → [spec](specs/chapters.md) (built, test run)\n- 📋 Bug reports on report.holy-grail.ch: general problems\n"),
            ("2026-12-05", "# Roadmap\n\n| Feature | Status |\n|---|---|\n| News + CVE restored ([spec](specs/x.md)) | 🔨 live |\n\n## Done\n- ✅ Chapters for series, 2026-12-05 ([spec](specs/archive/chapters.md))\n"),
            ("2026-12-06", "# Roadmap\n\n| Feature | Status |\n|---|---|\n| News + CVE restored ([spec](specs/x.md)) | ⏸️ paused |\n\n## Done\n- ✅ Chapters for series, 2026-12-05\n"),
        ])
        got = [(e.date, e.status, e.name) for e in features.events(d, "docs/roadmap.md")]
        self.assertEqual(got, [
            ("2026-12-01", "📋", "Chapters for series"),
            ("2026-12-03", "🔨", "Chapters for series"),
            ("2026-12-03", "📋", "Bug reports on report.holy-grail.ch: general problems"),
            ("2026-12-05", "🔨", "News + CVE restored"),
            ("2026-12-05", "✅", "Chapters for series"),
            ("2026-12-06", "⏸️", "News + CVE restored"),
        ])

    def test_not_feature_lines(self):
        d = repo_with([("2026-12-01", "# Roadmap\n\n## Open questions\n- Should we? ⭐ yes\n\n## By hand\n- ✋ Cloudflare: add hostnames\n\n| Feature | Status |\n|---|---|\n")])
        self.assertEqual(list(features.events(d, "docs/roadmap.md")), [])

    def test_missing_repo_or_file_is_empty(self):
        self.assertEqual(list(features.events("/nonexistent", "docs/roadmap.md")), [])
        self.assertEqual(list(features.events(repo_with([("2026-12-01", "# R\n")]), "docs/other.md")), [])


class Hook(unittest.TestCase):
    def test_page_gets_rule_tags_unless_it_has_its_own(self):
        sys.path.insert(0, str(HERE.parent / "tags"))
        import hook
        hook.RULES = tags.parse(CONF)
        page = types.SimpleNamespace(meta={}, file=types.SimpleNamespace(src_uri="claude/now.md"), title=None)
        hook.on_page_markdown("# Now\n\ntext", page=page, config=None, files=None)
        self.assertEqual(page.meta["tags"], ["Claude & batches"])
        own = types.SimpleNamespace(meta={"tags": ["Smart home"]}, file=types.SimpleNamespace(src_uri="claude/x.md"), title=None)
        hook.on_page_markdown("# Jellyfin", page=own, config=None, files=None)
        self.assertEqual(own.meta["tags"], ["Smart home"])
        none = types.SimpleNamespace(meta={}, file=types.SimpleNamespace(src_uri="email.md"), title=None)
        hook.on_page_markdown("# Email domain", page=none, config=None, files=None)
        self.assertNotIn("tags", none.meta)


def notes_with(pages):
    d = tempfile.mkdtemp()
    atexit.register(shutil.rmtree, d, True)
    run = lambda *a, **kw: subprocess.run(["git", "-C", d, "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", *a], check=True, capture_output=True, **kw)
    run("init", "-q")
    for date, path, text in pages:
        f = pathlib.Path(d, "docs", path)
        f.parent.mkdir(parents=True, exist_ok=True)
        f.write_text(text)
        run("add", "-A", "-f")
        env = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@example.com", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@example.com",
               "GIT_AUTHOR_DATE": f"{date}T12:00:00", "GIT_COMMITTER_DATE": f"{date}T12:00:00", "PATH": "/usr/bin:/bin"}
        run("commit", "-q", "-m", "x", env=env)
    return d


class Recent(unittest.TestCase):
    def test_pages_and_features_newest_first_with_tags(self):
        import recent
        notes = notes_with([
            ("2026-12-01", "jellyfin-tv.md", "# Jellyfin on the TV\n"),
            ("2026-12-02", "claude/reports/2026-12-02.md", "# Batch report | 2026-12-02\n"),
            ("2026-12-04", "jellyfin-tv.md", "# Jellyfin on the TV\n\nmore\n"),
            ("2026-12-04", "index.md", "# Index\n"),
            ("2026-12-04", "working/draft.md", "# Draft\n"),
        ])
        repo = repo_with([("2026-12-03", "# Roadmap\n- 🔨 Download watchdog → x\n")])
        md = recent.render(notes, [("beefy", repo)], tags.parse(CONF), limit=40)
        rows = [l for l in md.splitlines() if l.startswith("| 2026")]
        self.assertEqual(len(rows), 3)
        self.assertTrue(rows[0].startswith("| 2026-12-04 | [Jellyfin on the TV](jellyfin-tv.md) |"), rows[0])
        self.assertIn("updated", rows[0])
        self.assertIn("[Video streaming](tags.md#tag:video-streaming){ .tag-chip }", rows[0])
        self.assertTrue(rows[1].startswith("| 2026-12-03 | [🔨 Download watchdog](claude/roadmaps/beefy.md) |"), rows[1])
        self.assertIn("feature · beefy", rows[1])
        self.assertIn("Downloads", rows[1])
        self.assertIn("Batch report \\| 2026-12-02", rows[2])
        self.assertIn("🆕 new", rows[2])
        self.assertNotIn("Index", md)
        self.assertNotIn("Draft", md)

    def test_long_feature_names_are_cut(self):
        import recent
        repo = repo_with([("2026-12-03", "# Roadmap\n- 🔨 " + "Word " * 40 + "→ x\n")])
        md = recent.render(notes_with([("2026-12-01", "a.md", "# A\n")]), [("fastpi", repo)], tags.parse(CONF))
        row = next(l for l in md.splitlines() if "feature ·" in l)
        name = row.split("[🔨 ", 1)[1].split("](", 1)[0]
        self.assertEqual(len(name), 90)
        self.assertTrue(name.endswith("…"))

    def test_limit(self):
        import recent
        notes = notes_with([(f"2026-12-{d:02d}", f"p{d}.md", f"# Page {d}\n") for d in range(1, 6)])
        md = recent.render(notes, [], tags.parse(CONF), limit=3)
        self.assertEqual(len([l for l in md.splitlines() if l.startswith("| 2026")]), 3)


if __name__ == "__main__":
    unittest.main()
