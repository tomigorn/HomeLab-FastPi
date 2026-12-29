"""Static checks of the single-file picker page (app/static/index.html).

Independent of the gallery contents: only the page's own markup/script is inspected.
"""
import pathlib, re, struct, unittest
from html.parser import HTMLParser

PAGE = pathlib.Path(__file__).resolve().parent.parent / "app" / "static" / "index.html"


class _Collect(HTMLParser):
    def __init__(self):
        super().__init__()
        self.tags = []  # (tag, attrs dict)

    def handle_starttag(self, tag, attrs):
        self.tags.append((tag, dict(attrs)))


class StaticPageTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.html = PAGE.read_text(encoding="utf-8")
        p = _Collect()
        p.feed(cls.html)
        cls.tags = p.tags
        m = re.findall(r"<script(?:\s[^>]*)?>(.*?)</script>", cls.html, re.S)
        cls.js = "\n".join(m)

    def find(self, tag, **attrs):
        return [a for t, a in self.tags
                if t == tag and all(a.get(k.replace("_", "-")) == v for k, v in attrs.items())]

    def test_basic_document(self):
        self.assertTrue(self.html.lower().startswith("<!doctype html>"))
        self.assertTrue(self.find("meta", name="viewport"))
        self.assertTrue(self.find("html", lang="en"))

    def test_category_nav_with_aria_label(self):
        self.assertEqual(len(self.find("nav", aria_label="Categories")), 1)
        self.assertIn("aria-current", self.js)
        self.assertIn("IntersectionObserver", self.js)

    def test_sections_get_group_id(self):
        self.assertRegex(self.js, r"\.id\s*=\s*grp\.id")
        self.assertIn("location.hash", self.js)
        self.assertIn("scroll-margin-top", self.html)

    def test_reduced_motion_respected(self):
        self.assertIn("prefers-reduced-motion", self.html)

    def test_search_input_has_label(self):
        inputs = [a for a in self.find("input") if a.get("type") == "search"]
        self.assertEqual(len(inputs), 1)
        sid = inputs[0].get("id")
        self.assertTrue(sid)
        labelled = self.find("label", **{"for": sid}) or inputs[0].get("aria-label")
        self.assertTrue(labelled)
        self.assertIn("normalize(\"NFD\")", self.js.replace("'", '"'))
        self.assertIn("Escape", self.js)
        self.assertIn("No avatars match", self.html)

    def test_lazy_images(self):
        for prop in ('img.loading = eager ? "eager" : "lazy"', 'img.decoding = "async"', "img.width = 512",
                     "img.height = 512"):
            self.assertIn(prop, self.js)

    def test_buttons_present(self):
        self.assertTrue(self.find("button", id="ui-top"), "back-to-top button")
        self.assertTrue(self.find("button", id="ui-surprise"), "surprise button")
        self.assertIn("Back to top", self.html)
        self.assertIn("Surprise me", self.html)
        self.assertIn("No avatar yet", self.html)

    def test_surprise_never_picks(self):
        body = re.search(r"function surprise\(\)\s*\{(.*?)\n\}", self.js, re.S)
        self.assertIsNotNone(body, "surprise() function")
        self.assertNotIn("pick(", body.group(1))
        self.assertNotIn(".click(", body.group(1))

    def test_taken_marking_kept(self):
        self.assertIn(" · taken", self.js)
        self.assertRegex(self.js, r"disabled\s*=\s*a\.status\s*===\s*\"taken\"")

    def test_api_calls_kept(self):
        self.assertIn('fetch("api/state"', self.js)
        self.assertIn('fetch("api/pick"', self.js)

    def test_no_external_resources(self):
        for t, a in self.tags:
            for k in ("src", "href"):
                v = a.get(k) or ""
                if t in ("script", "link", "img", "iframe"):
                    self.assertNotRegex(v, r"^(https?:)?//", f"external {t} {k}={v}")
        self.assertNotRegex(self.html, r"@import|url\(\s*['\"]?(https?:)?//")

    def test_favicons_linked(self):
        """The tab shows the picker's own icon (SVG + PNG fallback + Apple touch icon)."""
        icons = {a.get("href"): a for a in self.find("link") if "icon" in (a.get("rel") or "")}
        self.assertEqual(icons["favicon.svg"].get("type"), "image/svg+xml")
        self.assertEqual(icons["favicon-32.png"].get("sizes"), "32x32")
        self.assertEqual(icons["apple-touch-icon.png"].get("rel"), "apple-touch-icon")
        self.assertNotIn("data:,", icons)
        static = PAGE.parent
        self.assertTrue(static.joinpath("favicon.svg").read_text().lstrip().startswith("<svg"))
        for name, size in (("favicon-32.png", 32), ("apple-touch-icon.png", 180)):
            head = static.joinpath(name).read_bytes()[:24]
            self.assertEqual(head[:8], b"\x89PNG\r\n\x1a\n", name)
            self.assertEqual(struct.unpack(">II", head[16:24]), (size, size), name)

    def test_ids_unique(self):
        ids = [a["id"] for _, a in self.tags if "id" in a]
        self.assertEqual(len(ids), len(set(ids)))

    def css_rule(self, selector):
        m = re.search(r"(?:^|[}\s])" + re.escape(selector) + r"\{([^}]*)\}", self.html)
        self.assertIsNotNone(m, selector)
        return m.group(1)

    def test_captions_hyphenate_instead_of_breaking_mid_word(self):
        name = self.css_rule(".name")
        self.assertIn("hyphens:auto", name)
        self.assertIn("-webkit-hyphens:auto", name)
        self.assertIn("overflow-wrap:break-word", name)
        self.assertNotIn("anywhere", name)
        self.assertIn("min-height:2.5em", name)
        self.assertIn("line-height:1.25", name)

    def test_tiles_align_to_the_top_of_their_row(self):
        self.assertIn("align-items:start", self.css_rule(".grid"))

    def test_long_words_get_soft_hyphens_in_the_caption_only(self):
        self.assertIn('querySelector(".name").textContent = hyphenate(', self.js)
        self.assertIn("\\u00ad", self.js)


    def test_thumbnails_via_picture_with_png_fallback(self):
        body = re.search(r"function picture\(a, sizes, eager\)\s*\{(.*?)\n\}", self.js, re.S)
        self.assertIsNotNone(body, "picture() helper")
        b = body.group(1)
        self.assertIn('"image/webp"', b)
        self.assertIn('".160.webp 160w, "', b)
        self.assertIn('".320.webp 320w"', b)
        self.assertIn(".sizes = sizes", b)
        self.assertIn('"img/" + a.id + ".png"', b)  # full PNG for browsers without WebP or without thumbs
        self.assertIn("a.color", b)  # tile colour while the image loads
        self.assertIn('fetchPriority = "high"', b)
        self.assertIn('"eager"', b)

    def test_only_the_first_tiles_load_eagerly(self):
        self.assertRegex(self.js, r"EAGER\s*=\s*\d+")
        self.assertIn("eager--", self.js.replace("eager -= 1", "eager--"))

    def test_tile_picture_reserves_its_square(self):
        self.assertIn("display:block", self.css_rule("button.av picture"))
        self.assertIn("aspect-ratio:1", self.css_rule("button.av img"))
        self.assertIn("background-clip:padding-box", self.css_rule("button.av img"))  # colour stays off the border

    def test_intro_links_the_profile_picture_wiki_page(self):
        links = self.find("a", href="https://wiki.holy-grail.ch/apps/profile-picture/")
        self.assertEqual(len(links), 1)
        self.assertEqual(links[0].get("target"), "_blank")
        self.assertIn("noopener", links[0].get("rel", ""))

    # owner 2026-12-28: after the pick a clear way home to sso.holy-grail.ch, above all right after sign-up (mockup option A)
    def test_go_to_my_apps_button_in_the_bar(self):
        links = self.find("a", id="ui-home")
        self.assertEqual(len(links), 1)
        self.assertIn("off", links[0].get("class", ""), "grey until an avatar is chosen")
        self.assertRegex(self.html, r'id="ui-home"[^>]*aria-label="Go to my apps"[^>]*><span class="long">Go to my apps&nbsp;&rarr;</span><span class="short">My apps&nbsp;&rarr;</span>')
        self.assertRegex(self.html, r'@media \(max-width:520px\)\{a\.pill\.home \.long,#ui-surprise \.long,', "short labels on phones")
        self.assertRegex(self.html, r'id="ui-surprise"[^>]*aria-label="Surprise me', "icon-only on phones keeps its name for screen readers")

    def test_button_turns_active_once_an_avatar_is_chosen(self):
        self.assertRegex(self.js, r'\$\("ui-home"\)\.classList\.toggle\("off", !mine\)')

    def test_button_cannot_be_used_without_an_avatar(self):
        # mandatory avatar: without one the bar button has no target and says why
        home = self.find("a", id="ui-home")[0]
        self.assertNotIn("href", home, "no href until an avatar is chosen")
        self.assertEqual(home.get("aria-disabled"), "true")
        self.assertRegex(self.js, r'mine \? h\.setAttribute\("href", APPS\) : h\.removeAttribute\("href"\)')
        self.assertRegex(self.js, r'const APPS = "https://sso\.holy-grail\.ch/"')

    def test_done_box_with_the_big_button_stays_after_a_pick(self):
        box = self.find("div", id="ui-done")
        self.assertEqual(len(box), 1)
        self.assertIn("hidden", box[0])
        self.assertEqual(len(self.find("a", id="ui-done-go", href="https://sso.holy-grail.ch/")), 1)
        self.assertRegex(self.js, r'\$\("ui-done"\)\.hidden = false')
        self.assertNotRegex(self.js, r'setMsg\(r\.ok \? name \+ " is yours\."', "the pick result no longer only fades away")

    def test_done_box_is_below_the_sticky_bar_inside_the_column(self):
        between = self.html[self.html.index('id="ui-bar"'):self.html.index('id="ui-done"')]
        self.assertIn("</div></div>", between, "the bar is closed before the box: it scrolls away and does not stay stuck on a phone")
        self.assertRegex(self.html, r'<div class="wrap"><div id="ui-done"')

    def test_welcome_box_for_a_new_account(self):
        # owner 2026-12-29: right after sign-up it must be really clear that this is the last step and the account can be used now
        box = self.find("section", id="ui-welcome")
        self.assertEqual(len(box), 1)
        self.assertIn("hidden", box[0])
        # owner 2026-12-29: "almost ready", and the avatar is mandatory: no skip
        self.assertRegex(self.html, r'id="ui-welcome"[^>]*>\s*<h2>[^<]*Your account is almost ready</h2>')
        self.assertIn("Last step", self.html)
        self.assertEqual(self.find("a", id="ui-skip"), [])
        self.assertNotIn("Skip for now", self.html)
        self.assertRegex(self.js, r'\$\("ui-welcome"\)\.hidden = !!mine')

    def test_welcome_box_sits_in_the_content_column(self):
        self.assertRegex(self.html, r'<div class="wrap"><section id="ui-welcome"')

    def test_big_button_never_breaks_inside_the_hostname(self):
        self.assertRegex(self.html, r'#ui-done-go\{white-space:nowrap\}')
        self.assertRegex(self.html, r'#ui-done-go \.host\{display:none\}|#ui-done-go \.host[,{]', "phones: the hostname is left out")

    def test_first_pick_says_the_account_is_ready_to_use(self):
        self.assertIn("You're all set", self.js)
        self.assertIn("ready to use", self.js)
        self.assertRegex(self.js, r'const first = !state\.avatars\.some\(a => a\.status === "mine"\)')

if __name__ == "__main__":
    unittest.main()
