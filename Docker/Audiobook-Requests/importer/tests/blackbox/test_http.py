"""HTTP behaviour of the importer: who may call what, quota, pages' data, the ABS and Prowlarr pass-throughs."""
import datetime
import json
import os
import shlex
import subprocess
import time
import urllib.parse
import unittest
from zoneinfo import ZoneInfo

import harness
from harness import ServiceTest, abs_item, abs_user, legacy_bug, wish
from mocks import SENSE

HASH = "a" * 40
GATED = ("/quota", "/all-requests", "/my-quota", "/library", "/library-cover/x", "/sizes")


class Health(ServiceTest):
    def test_health_from_anyone(self):
        status, _, body = self.svc.request("GET", "/health", peer="other")
        self.assertEqual((status, body), (200, b"ok"))

    def test_unknown_paths(self):
        self.assertEqual(self.svc.request("GET", "/nope", peer="other")[0], 404)
        self.assertEqual(self.svc.request("GET", "/abr", peer="abr")[0], 404)
        self.assertEqual(self.svc.request("POST", "/nope", peer="abr", body=b"{}")[0], 404)


class Callers(ServiceTest):
    def test_books_proxy_paths_refused_for_other_peers(self):
        for path in GATED:
            for peer in ("other", "abr"):
                self.assertEqual(self.svc.request("GET", path, peer=peer)[0], 403, (path, peer))

    def test_torrent_only_from_abr(self):
        for peer in ("other", "proxy"):
            self.assertEqual(self.svc.request("GET", "/prowlarr/torrent?guid=x", peer=peer)[0], 403)
        self.assertEqual(self.svc.request("GET", "/prowlarr/torrent?guid=x", peer="abr")[0], 404)

    def test_posts_only_from_abr(self):
        for path in ("/abr", "/prowlarr/api/v1/search"):
            for peer in ("other", "proxy"):
                self.assertEqual(self.svc.request("POST", path, peer=peer, body=b"{}")[0], 403, (path, peer))

    def test_abr_by_name_on_the_other_network(self):
        body = {"hash": HASH, "asin": "B000TEST01", "title": "T", "authors": "A"}
        self.assertEqual(self.svc.request("POST", "/abr", peer="abr-by-name", body=body)[0], 204)

    def test_abs_posts_never_pass(self):
        for peer in ("other", "abr", "proxy"):
            self.assertEqual(self.svc.request("POST", "/abs/api/libraries/x/scan", peer=peer, body=b"")[0], 404)
        self.assertEqual(self.svc.abs.calls, [])

    def test_other_prowlarr_gets_pass_for_anyone(self):
        status, _, body = self.svc.json("GET", "/prowlarr/api/v1/echo?x=1", peer="other", headers={"X-Api-Key": "k"})
        self.assertEqual((status, body["apikey"]), (200, "k"))


class BodyLimits(ServiceTest):
    def test_over_one_mb_is_refused_unread(self):
        for path in ("/abr", "/prowlarr/api/v1/search"):
            self.assertEqual(self.svc.headers_only("POST", path, 1024 * 1024 + 1), 413, path)

    def test_bad_content_length(self):
        for path in ("/abr", "/prowlarr/api/v1/search"):
            for bad in ("abc", "-5"):
                self.assertEqual(self.svc.headers_only("POST", path, bad), 400, (path, bad))

    def test_one_mb_exactly_passes_the_gate(self):
        body = b'{"hash": "%s", "pad": "%s"}' % (HASH.encode(), b"x" * 60000)
        self.assertEqual(self.svc.request("POST", "/abr", peer="abr", body=body)[0], 204)


class Webhook(ServiceTest):
    def test_valid_webhook_queues_a_pending_job(self):
        before = time.time()
        body = {"hash": HASH.upper(), "asin": "B000TEST01", "title": "The Yellow Wallpaper", "authors": "Charlotte Perkins Gilman, X Y",
                "source": "The Yellow Wallpaper by Charlotte Perkins Gilman [ENG / M4B]", "indexer": "MyAnonamouse"}
        self.assertEqual(self.svc.request("POST", "/abr", peer="abr", body=body)[0], 204)
        job = self.svc.jobs()[HASH]
        self.assertEqual(job["hash"], HASH)
        self.assertEqual(job["asin"], "B000TEST01")
        self.assertEqual(job["title"], "The Yellow Wallpaper")
        self.assertEqual(job["authors"], ["Charlotte Perkins Gilman", "X Y"])
        self.assertEqual(job["source"], body["source"])
        self.assertEqual(job["indexer"], "MyAnonamouse")
        self.assertEqual(job["state"], "pending")
        self.assertTrue(before - 1 <= job["added"] <= time.time() + 1)

    def test_duplicate_webhook_keeps_the_first(self):
        h = "b" * 40
        self.svc.request("POST", "/abr", peer="abr", body={"hash": h, "title": "first"})
        first = self.svc.jobs()[h]
        self.assertEqual(self.svc.request("POST", "/abr", peer="abr", body={"hash": h, "title": "second"})[0], 204)
        self.assertEqual(self.svc.jobs()[h], first)

    def test_bad_hash_and_bad_json(self):
        self.assertEqual(self.svc.request("POST", "/abr", peer="abr", body={"hash": "../../etc", "asin": "B000TEST01"})[0], 400)
        self.assertEqual(self.svc.request("POST", "/abr", peer="abr", body=b"not json")[0], 400)

    @legacy_bug("a JSON body that is not an object crashes the handler: the connection closes without a response")
    def test_json_that_is_not_an_object(self):
        self.assertEqual(self.svc.request("POST", "/abr", peer="abr", body=b"[1, 2]")[0], 400)
        self.assertEqual(self.svc.request("POST", "/abr", peer="abr", body=b"null")[0], 400)

    def test_placeholders_are_dropped(self):
        h = "c" * 40
        self.svc.request("POST", "/abr", peer="abr", body={"hash": h, "asin": "{bookASIN}", "title": "{bookTitle}", "authors": "", "source": "{x}"})
        job = self.svc.jobs()[h]
        self.assertIsNone(job["asin"])
        self.assertEqual((job["title"], job["authors"], job["source"]), ("", [], ""))

    def test_manual_pick_without_hash_waits_unbound(self):
        self.svc.request("POST", "/abr", peer="abr", body={"hash": "{torrentInfoHash}", "asin": "B000TEST02", "title": "Manual"})
        key, job = next((k, j) for k, j in self.svc.jobs().items() if k.startswith("unbound-"))
        self.assertEqual(key, f"unbound-{job['added']:.0f}")
        self.assertIsNone(job["hash"])
        self.assertEqual(job["state"], "unbound")


class Quota(ServiceTest):
    def setUp(self):
        super().setUp()
        self.svc.abr.wishlist, self.svc.abr.manual, self.svc.abr.fail = [], [], False
        self.svc.write_ledger({})

    def iso(self, days_ago):
        return time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(time.time() - days_ago * 86400))

    def wishes(self, user, n, days_ago=1):
        return [wish(f"B{i}", f"T{i}", user, self.iso(days_ago)) for i in range(n)]

    def quota(self, user, method="POST"):
        headers = {"X-Original-Method": method}
        if user is not None:
            headers["X-authentik-username"] = user
        return self.svc.request("GET", "/quota", peer="proxy", headers=headers)[0]

    def test_non_post_is_always_allowed_without_asking_abr(self):
        self.assertEqual(self.quota("jane", "GET"), 204)
        self.assertEqual(self.svc.abr.named("GET", "/api/requests"), [])

    def test_fifth_allowed_sixth_refused(self):
        self.svc.abr.wishlist = self.wishes("jane", 4)
        self.assertEqual(self.quota("jane"), 204)
        self.svc.abr.wishlist = self.wishes("jane", 5)
        self.assertEqual(self.quota("jane"), 403)

    def test_other_users_and_old_requests_do_not_count(self):
        self.svc.abr.wishlist = self.wishes("john", 5) + self.wishes("jane", 5, days_ago=8)
        self.assertEqual(self.quota("jane"), 204)

    def test_manual_requests_count(self):
        self.svc.abr.wishlist = self.wishes("jane", 3)
        self.svc.abr.manual = [{"id": i, "title": "M", "authors": [], "user_username": "jane", "updated_at": self.iso(2)} for i in range(2)]
        self.assertEqual(self.quota("jane"), 403)

    def test_no_user_or_abr_down_refuses(self):
        self.assertEqual(self.quota(None), 403)
        self.assertEqual(self.quota(""), 403)
        self.svc.abr.fail = True
        self.assertEqual(self.quota("jane"), 403)

    def test_deleted_requests_keep_counting_through_the_ledger(self):
        self.svc.abr.wishlist = self.wishes("jane", 5)
        self.assertEqual(self.quota("jane"), 403)
        ledger = self.svc.ledger()
        self.assertEqual(sorted(ledger), [f"jane|B{i}" for i in range(5)])
        self.assertEqual(ledger["jane|B0"]["user"], "jane")
        self.assertAlmostEqual(ledger["jane|B0"]["at"], time.time() - 86400, delta=5)
        self.svc.abr.wishlist = []
        self.assertEqual(self.quota("jane"), 403)

    def test_admins_have_the_same_limit(self):
        self.svc.abr.wishlist = self.wishes("owner", 5)
        self.assertEqual(self.quota("owner"), 403)


class MyQuota(ServiceTest):
    NOW = None

    def setUp(self):
        super().setUp()
        self.svc.abr.wishlist = []

    def ledger(self, *entries):
        now = time.time()
        return {f"{u}|B{i}": {"user": u, "at": now - d * 86400} for i, (u, d) in enumerate(entries)}

    def test_no_user_is_a_400_null(self):
        status, headers, body = self.svc.request("GET", "/my-quota", peer="proxy")
        self.assertEqual((status, body), (400, b"null"))
        self.assertEqual(headers.get("content-type"), "application/json")

    def test_own_count_only(self):
        self.svc.write_ledger(self.ledger(("jane", 1), ("jane", 2), ("john", 1), ("jane", 8)))
        status, headers, q = self.svc.json("GET", "/my-quota", peer="proxy", headers={"X-authentik-username": "jane"})
        self.assertEqual((status, q), (200, {"used": 2, "limit": 5, "days": 7, "freesAt": None}))
        self.assertEqual(headers.get("cache-control"), "no-store")

    def test_full_says_when_the_oldest_slot_frees(self):
        ledger = self.ledger(*[("jane", d) for d in (1, 2, 3, 4, 6.5)])
        self.svc.write_ledger(ledger)
        _, _, q = self.svc.json("GET", "/my-quota", peer="proxy", headers={"X-authentik-username": "jane"})
        oldest = min(v["at"] for v in ledger.values())
        self.assertEqual(q["used"], 5)
        self.assertEqual(q["freesAt"], time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(oldest + 7 * 86400)))


ZURICH = ZoneInfo("Europe/Zurich")


class QuotaLocalTime(ServiceTest):
    """ABR writes updated_at with datetime.now() in its container (TZ=Europe/Zurich): naive times are local time, read in the importer's TZ."""
    ENV = {"TZ": "Europe/Zurich"}

    def setUp(self):
        super().setUp()
        self.svc.abr.wishlist, self.svc.abr.manual, self.svc.abr.fail = [], [], False
        self.svc.write_ledger({})

    def local(self, seconds_ago):
        return datetime.datetime.fromtimestamp(time.time() - seconds_ago, ZURICH).strftime("%Y-%m-%dT%H:%M:%S")

    def quota(self, user):
        return self.svc.request("GET", "/quota", peer="proxy", headers={"X-Original-Method": "POST", "X-authentik-username": user})[0]

    def test_naive_times_are_local(self):
        self.svc.abr.wishlist = [wish("B0", "T0", "jane", self.local(86400))]
        self.assertEqual(self.quota("jane"), 204)
        self.assertAlmostEqual(self.svc.ledger()["jane|B0"]["at"], time.time() - 86400, delta=5)

    def test_window_edge_is_measured_in_local_time(self):
        self.svc.abr.wishlist = [wish(f"B{i}", f"T{i}", "jane", self.local(7 * 86400 - 1200)) for i in range(5)]
        self.assertEqual(self.quota("jane"), 403)
        self.svc.write_ledger({})
        self.svc.abr.wishlist = [wish(f"B{i}", f"T{i}", "jane", self.local(7 * 86400 + 1200)) for i in range(5)]
        self.assertEqual(self.quota("jane"), 204)

    def test_log_lines_are_stamped_in_local_time(self):
        self.quota("")
        first = self.svc.wait_for(lambda: next((l for l in self.svc.log_text().splitlines() if "refused" in l), None), what="a log line")
        stamped = datetime.datetime.strptime(first[:19], "%Y-%m-%d %H:%M:%S").replace(tzinfo=ZURICH)
        self.assertLess(abs(time.time() - stamped.timestamp()), 300, first)


class QuotaLocalTimeFixedDates(ServiceTest):
    """Fixed dates around a week boundary and both DST switches (values from the Python's datetime.fromisoformat(...).timestamp())."""
    ENV = {"TZ": "Europe/Zurich", "QUOTA_DAYS": "36500"}
    EXPECTED = {
        "2026-11-08T23:30:00": 1794177000.0,   # Sunday 23:30 CET
        "2026-11-09T00:30:00": 1794180600.0,   # Monday 00:30 CET
        "2026-01-01T00:00:00": 1767222000.0,
        "2026-07-01T00:00:00": 1782856800.0,
        "2026-03-29T01:30:00": 1774744200.0,   # before the spring switch (CET)
        "2026-03-29T02:30:00": 1774747800.0,   # does not exist: read with the offset before the switch
        "2026-03-29T03:30:00": 1774747800.0,   # CEST
        "2026-10-25T01:30:00": 1792884600.0,
        "2026-10-25T02:30:00": 1792888200.0,   # twice: the first (CEST)
        "2026-10-25T03:30:00": 1792895400.0,
        "2026-07-01T12:00:00.250000": 1782900000.25,
        "2026-07-01 12:00:00": 1782900000.0,
        "2026-07-01T12:00:00+00:00": 1782907200.0,
        "2026-07-01T12:00:00Z": 1782907200.0,
        "2026-01-01": 1767222000.0,
    }

    def test_ledger_times(self):
        self.svc.abr.wishlist = [wish(f"B{i}", "T", "jane", at) for i, at in enumerate(self.EXPECTED)]
        self.svc.abr.manual, self.svc.abr.fail = [], False
        self.svc.write_ledger({})
        self.svc.request("GET", "/quota", peer="proxy", headers={"X-Original-Method": "POST", "X-authentik-username": "jane"})
        ledger = self.svc.ledger()
        got = {at: ledger[f"jane|B{i}"]["at"] for i, at in enumerate(self.EXPECTED)}
        self.assertEqual(got, self.EXPECTED)


@unittest.skipIf(harness.LEGACY, "the Python has python3 in its image instead of a probe")
class Probe(ServiceTest):
    """--probe <http url>: the status line's code on stdout, for checks that run inside the shell-less image (docker exec)."""

    def probe(self, url):
        cmd = shlex.split(os.environ["IMPORTER_CMD"]) + ["--probe", url]
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=20)
        return r.returncode, r.stdout.strip()

    def test_status_code_of_any_answer(self):
        self.assertEqual(self.probe(f"http://127.0.0.1:{self.svc.port}/health"), (0, "200"))
        self.assertEqual(self.probe(f"http://127.0.0.1:{self.svc.port}/quota"), (0, "403"))

    def test_nothing_listening_or_not_http(self):
        self.assertEqual(self.probe(f"http://127.0.0.1:{harness.free_port()}/")[0], 1)
        self.assertEqual(self.probe("https://127.0.0.1/")[0], 2)
        self.assertEqual(self.probe("http://example.com/")[0], 2)


class AllRequests(ServiceTest):
    NOW_JOB = {"hash": "h2" * 20, "asin": "A2", "title": "T", "authors": [], "source": "", "indexer": "", "state": "pending", "added": 0}

    @classmethod
    def prepare(cls, svc):
        svc.write_jobs({cls.NOW_JOB["hash"]: cls.NOW_JOB, "h3" * 20: dict(cls.NOW_JOB, hash="h3" * 20, asin="A3", state="done")})
        svc.abs.users = [abs_user("jane")]
        svc.abs.items = {"en": [abs_item("1", asin="A3", size=4321)]}
        svc.qbit.torrents = [{"hash": "h2" * 20, "category": "abr", "progress": 0.2, "added_on": int(time.time()), "size": 555,
                              "content_path": str(svc.downloads / "x")}]

    def setUp(self):
        super().setUp()
        self.svc.abr.fail = False
        self.svc.abr.wishlist = [wish("A1", "TA1", "jane", "2026-10-20T10:00:00"),
                                 dict(wish("A2", "TA2", "john", "2026-10-25T10:00:00", downloaded=True),
                                      requests=[{"user_username": "john", "updated_at": "2026-10-25T10:00:00"},
                                                {"user_username": "jane", "updated_at": "2026-10-26T09:00:00"}]),
                                 wish("A3", "TA3", "jane", "2026-10-24T10:00:00", downloaded=True)]
        self.svc.abr.manual = [{"id": 7, "title": "M", "authors": ["A"], "user_username": "jane", "updated_at": "2026-10-22T10:00:00", "downloaded": False}]

    def test_everyones_requests_newest_first_with_status_and_sizes(self):
        status, headers, rows = self.svc.json("GET", "/all-requests", peer="proxy", headers={"X-authentik-username": "jane"})
        self.assertEqual(status, 200)
        self.assertEqual(headers.get("cache-control"), "no-store")
        self.assertEqual([(r["title"], r["requested_by"], r["status"]) for r in rows],
                         [("TA2", "jane", "downloading"), ("TA2", "john", "downloading"), ("TA3", "jane", "in library"),
                          ("M", "jane", "open"), ("TA1", "jane", "open")])
        self.assertEqual(rows[0], {"title": "TA2", "author": "Jane Doe, X", "cover": "https://img/A2.jpg", "asin": "A2", "size": 555,
                                   "requested_by": "jane", "requested": "2026-10-26T09:00:00", "status": "downloading"})
        self.assertEqual(rows[2]["size"], 4321)
        self.assertEqual(rows[3], {"title": "M", "author": "A", "cover": None, "asin": None, "size": None, "requested_by": "jane",
                                   "requested": "2026-10-22T10:00:00", "status": "open"})
        self.assertIsNone(rows[4]["size"])

    def test_sizes_follow_the_viewers_abs_account(self):
        _, _, rows = self.svc.json("GET", "/all-requests", peer="proxy", headers={"X-authentik-username": "nobody"})
        self.assertEqual({r["asin"]: r["size"] for r in rows if r["asin"]}, {"A1": None, "A2": 555, "A3": None})

    def test_abr_down_is_a_502_with_an_empty_list(self):
        self.svc.abr.fail = True
        status, _, body = self.svc.request("GET", "/all-requests", peer="proxy", headers={"X-authentik-username": "jane"})
        self.assertEqual((status, body), (502, b"[]"))

    @unittest.skipIf(harness.LEGACY, "Rust only: the Python has no /counts")
    def test_counts_for_the_activity_page_only_through_traefik(self):
        status, headers, counts = self.svc.json("GET", "/counts", peer="traefik")
        self.assertEqual((status, headers.get("cache-control")), (200, "no-store"))
        self.assertEqual(counts, {"open": 2, "failed": 0}, "TA1 and the manual M are open; TA2 and TA3 are downloaded")
        for peer in ("proxy", "abr", "other"):
            self.assertEqual(self.svc.request("GET", "/counts", peer=peer)[0], 403, peer)
        self.svc.abr.fail = True
        self.assertEqual(self.svc.request("GET", "/counts", peer="traefik")[:3:2], (502, b"{}"))


class Library(ServiceTest):
    @classmethod
    def prepare(cls, svc):
        svc.abs.users = [abs_user("jane", explicit=False), abs_user("root", "root"), abs_user("local", oidc=False),
                         abs_user("kids", all_tags=False, tags=["kids"]), abs_user("off")]
        svc.abs.users[-1]["isActive"] = False
        svc.abs.items = {"en": [abs_item("1", asin="A1"), abs_item("2", tags=["kids"]), abs_item("3", explicit=True)],
                         "de": [abs_item("4", lib="de", size=300)], "pod": [abs_item("9", lib="pod")]}

    def listing(self, user):
        return self.svc.json("GET", "/library", peer="proxy", headers={"X-authentik-username": user} if user is not None else {})

    def test_unknown_viewer(self):
        status, headers, out = self.listing("post-update-nobody")
        self.assertEqual((status, out), (200, {"count": 0, "items": [], "noAbsUser": True, "abs": "https://audiobookshelf.holy-grail.ch/item/"}))
        self.assertEqual(headers.get("cache-control"), "no-store")
        self.assertEqual(self.listing(None)[2]["noAbsUser"], True)

    def test_viewer_sees_only_what_abs_allows(self):
        status, _, out = self.listing("jane")
        self.assertEqual(status, 200)
        self.assertEqual((out["count"], out["noAbsUser"]), (3, False))
        self.assertEqual([r["id"] for r in out["items"]], ["1", "2", "4"])
        self.assertEqual(out["items"][0], {"id": "1", "title": "T1", "subtitle": "Sub", "author": "Jane Doe", "narrator": "John Roe",
                                           "series": "Saga #1", "duration": 3600, "size": 100, "added": "2026-02-07T00:47:00Z",
                                           "library": "[EN] Audiobooks", "asin": "A1", "year": "2010"})
        self.assertEqual(out["items"][2]["library"], "[DE] Hörbücher")
        text = json.dumps(out)
        for leak in ("SECRET-TOKEN", "example.com", "/audiobooks/EN", "long text", "relPath"):
            self.assertNotIn(leak, text)

    def test_tag_rules(self):
        self.assertEqual([r["id"] for r in self.listing("kids")[2]["items"]], ["2"])

    def test_root_local_and_inactive_accounts_are_not_viewers(self):
        for name in ("root", "local", "off", "JANE"):
            self.assertEqual(self.listing(name)[2]["noAbsUser"], True, name)

    def test_abs_is_read_with_the_importers_key_only(self):
        self.listing("jane")
        self.assertTrue(all(c.method == "GET" for c in self.svc.abs.calls))
        for c in self.svc.abs.calls:
            self.assertEqual(c.headers.get("authorization"), "Bearer abs-importer-key")


class LibraryAbsDown(ServiceTest):
    ENV = {"ABS_URL": "http://127.0.0.1:1"}

    def test_library_and_sizes_say_502(self):
        status, _, out = self.svc.json("GET", "/library", peer="proxy", headers={"X-authentik-username": "jane"})
        self.assertEqual((status, out), (502, {"error": "Audiobookshelf not reachable"}))
        status, _, out = self.svc.json("GET", "/sizes", peer="proxy", headers={"X-authentik-username": "jane"})
        self.assertEqual((status, out), (502, {}))
        self.assertEqual(self.svc.request("GET", "/library-cover/1", peer="proxy", headers={"X-authentik-username": "jane"})[0], 404)

    def test_abs_pass_through_says_502(self):
        for path in ("/abs/api/libraries", "/abs/api/libraries/x/search?q=a"):
            status, _, body = self.svc.request("GET", path, peer="other", headers={"Authorization": "Bearer abr-readonly-key"})
            self.assertEqual((status, body), (502, b"{}"), path)


class Cover(ServiceTest):
    @classmethod
    def prepare(cls, svc):
        svc.abs.users = [abs_user("jane", explicit=False)]
        svc.abs.items = {"en": [abs_item("li_1", asin="A1"), abs_item("li_3", explicit=True)]}

    def cover(self, item, user="jane"):
        return self.svc.request("GET", f"/library-cover/{item}", peer="proxy", headers={"X-authentik-username": user})

    def test_visible_cover(self):
        status, headers, body = self.cover("li_1")
        self.assertEqual((status, body), (200, self.svc.abs.cover))
        self.assertEqual(headers.get("content-type"), "image/webp")
        self.assertEqual(headers.get("cache-control"), "private, max-age=86400")
        call = self.svc.abs.named("GET", "/api/items/li_1/cover")[0]
        self.assertEqual((call.query.get("width"), call.query.get("format")), (["240"], ["webp"]))

    def test_hidden_bad_or_foreign(self):
        self.assertEqual(self.cover("li_3")[0], 404)
        self.assertEqual(self.cover("li_1", user="nobody")[0], 404)
        for bad in ("../x", "a?b=c", "a/b", "x" * 65):
            self.assertEqual(self.cover(bad)[0], 404, bad)
        self.assertEqual(self.svc.abs.named("GET", "/api/items/li_3/cover"), [])

    def test_abs_cover_error_is_a_404(self):
        self.svc.abs.cover_status = 500
        try:
            self.assertEqual(self.cover("li_1")[0], 404)
        finally:
            self.svc.abs.cover_status = 200


class Sizes(ServiceTest):
    @classmethod
    def prepare(cls, svc):
        svc.abs.users = [abs_user("jane", explicit=False)]
        svc.abs.items = {"en": [abs_item("1", asin="A1"), abs_item("3", asin="A3", explicit=True, size=333)]}
        now = int(time.time())
        svc.write_jobs({"h3" * 20: {"hash": "h3" * 20, "asin": "A3", "state": "pending", "added": now},
                        "h9" * 20: {"hash": "h9" * 20, "asin": "A9", "state": "pending", "added": now},
                        "h8" * 20: {"hash": "h8" * 20, "asin": "A8", "state": "failed", "added": now}})
        svc.qbit.torrents = [{"hash": "h3" * 20, "category": "abr", "progress": 0.1, "added_on": now, "size": 777, "content_path": "/x"},
                             {"hash": "h9" * 20, "category": "abr", "progress": 0.1, "added_on": now, "size": 555, "content_path": "/x"},
                             {"hash": "h8" * 20, "category": "abr", "progress": 0.1, "added_on": now, "size": 111, "content_path": "/x"}]

    def test_abs_sizes_for_visible_books_and_torrent_sizes_while_downloading(self):
        status, _, out = self.svc.json("GET", "/sizes", peer="proxy", headers={"X-authentik-username": "jane"})
        self.assertEqual((status, out), (200, {"A1": 100, "A9": 555}))

    def test_unknown_viewer_gets_only_downloads(self):
        status, _, out = self.svc.json("GET", "/sizes", peer="proxy", headers={"X-authentik-username": "nobody"})
        self.assertEqual((status, out), (200, {"A9": 555}))


class AbsPassThrough(ServiceTest):
    @classmethod
    def prepare(cls, svc):
        svc.abs.search = {"en": {"book": [{"libraryItem": {"id": "1"}}], "series": [{"x": 1}], "authors": []},
                          "de": {"book": [{"libraryItem": {"id": "2"}}]}, "pod": {"book": [{"libraryItem": {"id": "p"}}]}}

    AUTH = {"Authorization": "Bearer abr-readonly-key"}

    def test_get_passes_through_with_the_callers_key(self):
        status, headers, out = self.svc.json("GET", "/abs/api/libraries", peer="other", headers=self.AUTH)
        self.assertEqual((status, out), (200, {"libraries": self.svc.abs.libraries}))
        self.assertEqual(headers.get("content-type"), "application/json")
        self.assertEqual(self.svc.abs.calls[0].headers.get("authorization"), "Bearer abr-readonly-key")

    def test_search_asks_every_book_library(self):
        status, _, out = self.svc.json("GET", "/abs/api/libraries/en/search?q=Sense%20and&limit=5", peer="other", headers=self.AUTH)
        self.assertEqual((status, out), (200, {"book": [{"libraryItem": {"id": "1"}}, {"libraryItem": {"id": "2"}}]}))
        searched = [c for c in self.svc.abs.calls if c.route.endswith("/search")]
        self.assertEqual(sorted(c.route for c in searched), ["/api/libraries/de/search", "/api/libraries/en/search", "/api/libraries/other/search"])
        self.assertTrue(all(c.query == {"q": ["Sense and"], "limit": ["5"]} for c in searched))
        self.assertTrue(all(c.headers.get("authorization") == "Bearer abr-readonly-key" for c in self.svc.abs.calls))

    def test_abs_errors_keep_their_status(self):
        status, _, body = self.svc.request("GET", "/abs/api/libraries", peer="other", headers={"Authorization": "Bearer wrong"})
        self.assertEqual((status, body), (401, b"{}"))
        status, _, body = self.svc.request("GET", "/abs/api/items/missing", peer="other", headers=self.AUTH)
        self.assertEqual((status, body), (404, b"{}"))


class ProwlarrPassThrough(ServiceTest):
    @classmethod
    def prepare(cls, svc):
        svc.abr.wishlist = [wish(None, "Sense and Sensibility", "jane", "2026-10-20T10:00:00", authors=("Jane Austen",), narrators=("Karen Savage",)),
                            wish(None, "Lonely", "jane", "2026-10-20T10:00:00", authors=("Nobody Here",))]

    def search(self, query, peer="other"):
        return self.svc.json("GET", f"/prowlarr/api/v1/search?query={query}&type=search&limit=100&categories=3030", peer=peer,
                             headers={"X-Api-Key": "pk", "Accept": "application/json"})

    def test_plain_get_passes_headers_status_and_body(self):
        status, headers, out = self.svc.json("GET", "/prowlarr/api/v1/echo?x=1&y=2", peer="other",
                                             headers={"X-Api-Key": "pk", "Accept": "application/json", "X-Other": "dropped"})
        self.assertEqual((status, out), (200, {"apikey": "pk", "path": "/api/v1/echo?x=1&y=2", "accept": "application/json"}))
        self.assertEqual(headers.get("content-type"), "application/json")
        status, headers, body = self.svc.request("GET", "/prowlarr/api/v1/unauthorized", peer="other")
        self.assertEqual((status, body, headers.get("content-type")), (401, b"Unauthorized", "text/plain"))

    def test_search_hands_abr_only_the_winner_with_the_narrator_first(self):
        status, _, out = self.search("Sense+and+Sensibility")
        self.assertEqual(status, 200)
        self.assertEqual([r["guid"] for r in out], ["https://www.myanonamouse.net/t/1039841"])
        self.assertTrue(out[0]["downloadUrl"].startswith("http://audiobook-importer:8000/prowlarr/torrent?guid=https%3A%2F%2Fwww.myanonamouse.net%2Ft%2F1039841"))
        self.assertIn("abr-newest-3", out[0]["indexerFlags"])
        queries = [c.query["query"][0] for c in self.svc.prowlarr.named("GET", "/api/v1/search")]
        self.assertEqual(queries, ["Sense and Sensibility", "Sense and Sensibility Karen Savage"])
        self.assertTrue(all(c.headers.get("x-api-key") == "pk" for c in self.svc.prowlarr.calls))
        self.assertEqual(self.svc.abr.calls[0].headers.get("authorization"), "Bearer abr-importer-key")

    def test_no_release_by_the_author_means_nothing(self):
        status, _, out = self.search("Lonely")
        self.assertEqual((status, out), (200, []))
        line = self.svc.wait_for(lambda: next((l for l in self.svc.log_text().splitlines() if "no release by Nobody Here" in l), None), what="the warning")
        self.assertEqual(line.split()[2], "WARNING", line)

    def test_unknown_book_keeps_language_and_seeder_rules(self):
        self.svc.prowlarr.results = lambda q: [dict(SENSE[0], title="X by Y [GER / M4B]"), dict(SENSE[1], seeders=0),
                                              dict(SENSE[2], title="X by Y [ENG / MP3]", guid="win")]
        try:
            status, _, out = self.search("Unknown+Book")
        finally:
            self.svc.prowlarr.results = lambda q: SENSE
        self.assertEqual((status, [r["guid"] for r in out]), (200, ["win"]))

    def test_search_error_passes_through(self):
        self.svc.prowlarr.search_status = 500
        try:
            status, _, body = self.svc.request("GET", "/prowlarr/api/v1/search?query=Sense+and+Sensibility&type=search", peer="other")
        finally:
            self.svc.prowlarr.search_status = 200
        self.assertEqual((status, body), (500, b"search failed"))


class Grab(ServiceTest):
    BODY = {"guid": "https://www.myanonamouse.net/t/1039841", "indexerId": 1}
    HEADERS = {"X-Api-Key": "pk", "Content-Type": "application/json"}

    def setUp(self):
        super().setUp()
        self.svc.prowlarr.grab_statuses = []
        self.svc.prowlarr.indexers[0]["fields"][0]["value"] = True

    def grab(self):
        return self.svc.json("POST", "/prowlarr/api/v1/search", peer="abr", body=self.BODY, headers=self.HEADERS)

    def test_grab_passes_through(self):
        status, _, out = self.grab()
        self.assertEqual((status, out), (200, {"grabbed": self.BODY}))
        self.assertEqual([c.method for c in self.svc.prowlarr.calls], ["POST"])

    def test_failed_wedge_grab_retries_once_without_the_wedge_and_restores_it(self):
        self.svc.prowlarr.grab_statuses = [400]
        status, _, out = self.grab()
        self.assertEqual((status, out), (200, {"grabbed": self.BODY}))
        self.assertEqual([(c.method, c.route) for c in self.svc.prowlarr.calls],
                         [("POST", "/api/v1/search"), ("GET", "/api/v1/indexer"), ("PUT", "/api/v1/indexer/1"),
                          ("POST", "/api/v1/search"), ("PUT", "/api/v1/indexer/1")])
        puts = self.svc.prowlarr.named("PUT", "/api/v1/indexer/1")
        self.assertEqual([p.query for p in puts], [{"forceSave": ["true"]}] * 2)
        self.assertEqual([next(f["value"] for f in p.json()["fields"] if f["name"] == "useFreeleechWedge") for p in puts], [False, True])
        self.assertEqual([p.json()["fields"][1] for p in puts], [{"name": "mamId", "value": "secret"}] * 2)
        self.assertTrue(all(c.headers.get("x-api-key") == "pk" for c in self.svc.prowlarr.calls))
        self.assertTrue(self.svc.prowlarr.wedge())

    def test_wedge_is_restored_even_when_the_retry_fails(self):
        self.svc.prowlarr.grab_statuses = [400, 503]
        status, _, out = self.grab()
        self.assertEqual((status, out), (503, {"message": "grab failed"}))
        self.assertTrue(self.svc.prowlarr.wedge())
        self.assertEqual(len(self.svc.prowlarr.named("PUT", "/api/v1/indexer/1")), 2)

    def test_no_retry_when_the_wedge_is_already_off(self):
        self.svc.prowlarr.indexers[0]["fields"][0]["value"] = False
        self.svc.prowlarr.grab_statuses = [400]
        status, _, out = self.grab()
        self.assertEqual((status, out), (400, {"message": "grab failed"}))
        self.assertEqual([c.method for c in self.svc.prowlarr.calls], ["POST", "GET"])


class TorrentFile(ServiceTest):
    HEADERS = {"X-Api-Key": "pk", "Content-Type": "application/json"}

    def setUp(self):
        super().setUp()
        self.svc.qbit.torrents = []
        self.svc.prowlarr.grab_statuses = []
        self.added = {}

        def on_grab(body):
            h = self.added.get(body["guid"])
            if h:
                self.svc.qbit.torrents.append({"hash": h, "category": "abr", "added_on": int(time.time()), "progress": 0, "size": 1, "content_path": "/x"})
        self.svc.prowlarr.on_grab = on_grab

    def tearDown(self):
        self.svc.prowlarr.on_grab = None

    def grab(self, guid):
        return self.svc.request("POST", "/prowlarr/api/v1/search", peer="abr", body={"guid": guid, "indexerId": 1}, headers=self.HEADERS)[0]

    def export_for(self, guid):
        self.svc.qbit.reset()
        status, headers, body = self.svc.request("GET", "/prowlarr/torrent?guid=" + urllib.parse.quote(guid, safe=""), peer="abr")
        exports = [c.query.get("hash", [""])[0] for c in self.svc.qbit.named("GET", "/api/v2/torrents/export")]
        return status, body, exports

    def test_each_guid_gets_the_torrent_its_own_grab_added(self):
        a, b = "https://www.myanonamouse.net/t/1", "https://www.myanonamouse.net/t/2"
        self.added = {a: "a" * 40, b: "b" * 40}
        self.assertEqual((self.grab(a), self.grab(b)), (200, 200))
        self.assertEqual(self.export_for(a), (200, self.svc.qbit.export_bytes, ["a" * 40]))
        self.assertEqual(self.export_for(b), (200, self.svc.qbit.export_bytes, ["b" * 40]))
        self.assertEqual(self.export_for("https://www.myanonamouse.net/t/3"), (404, b"not found", []))

    def test_a_grab_that_added_no_new_torrent_is_a_404_not_another_book(self):
        self.svc.qbit.torrents = [{"hash": "c" * 40, "category": "abr", "added_on": int(time.time()), "progress": 0, "size": 1, "content_path": "/x"}]
        dup = "https://www.myanonamouse.net/t/9"
        self.assertEqual(self.grab(dup), 200)
        self.assertEqual(self.export_for(dup), (404, b"not found", []))

    def test_nothing_fresh_is_a_404_never_a_mam_download(self):
        now = int(time.time())
        self.svc.qbit.torrents = [{"hash": "1" * 40, "category": "abr", "added_on": now - 1000, "progress": 1, "size": 1, "content_path": "/x"}]
        status, _, body = self.svc.request("GET", "/prowlarr/torrent?guid=x", peer="abr")
        self.assertEqual((status, body), (404, b"not found"))
        self.assertEqual(self.svc.prowlarr.calls, [])


if __name__ == "__main__":
    unittest.main()


def owned_item(i, lib, title, author, narrator="", language="English", asin=None, abridged=False):
    it = abs_item(i, lib=lib, asin=asin, title=title)
    it["media"]["metadata"].update({"subtitle": None, "authorName": author, "narratorName": narrator, "seriesName": "", "language": language, "abridged": abridged})
    return it


HUNGER, PANEM = "B07HHH7L77", "B007JFJ24O"


@unittest.skipIf(harness.LEGACY, "Rust only: the Python has no library check")
class LibraryCheck(ServiceTest):
    @classmethod
    def prepare(cls, svc):
        svc.abs.users = [abs_user("jane"), abs_user("kim", libs=["de"], all_libs=False)]
        svc.abs.items = {"en": [owned_item("li_hg", "en", "The Hunger Games", "Suzanne Collins", "Carolyn McCormick", language=None)],
                         "de": [owned_item("li_de", "de", "Gefährliche Liebe", "Suzanne Collins", language="German")]}
        svc.audible.products = {
            HUNGER: {"asin": HUNGER, "title": "The Hunger Games", "subtitle": "Hunger Games, Book One", "language": "english", "format_type": "unabridged",
                     "authors": [{"name": "Suzanne Collins"}], "narrators": [{"name": "Tatiana Maslany"}], "series": [{"title": "The Hunger Games"}]},
            PANEM: {"asin": PANEM, "title": "Tödliche Spiele", "subtitle": "Die Tribute von Panem 1", "language": "german", "format_type": "unabridged",
                    "authors": [{"name": "Suzanne Collins"}], "series": [{"title": "Die Tribute von Panem"}]},
        }

    def setUp(self):
        super().setUp()
        self.svc.abr.wishlist, self.svc.abr.manual, self.svc.abr.fail = [], [], False
        self.svc.write_ledger({})

    TEXT = "Already in the library: The Hunger Games (EN), read by Carolyn McCormick."

    def owned(self, user, asins, groups=""):
        return self.svc.json("GET", "/owned?asin=" + ",".join(asins), peer="proxy", headers={"X-authentik-username": user, "X-authentik-groups": groups})

    def gate(self, uri, user="jane", groups="streaming-requesters", method="POST", body=None, ctype=None, verb="GET"):
        headers = {"X-Original-Method": method, "X-Original-URI": uri, "X-authentik-username": user, "X-authentik-groups": groups}
        if ctype:
            headers["Content-Type"] = ctype
        status, h, _ = self.svc.request(verb, "/gate", peer="proxy", headers=headers, body=body)
        return status, h

    def test_page_data_says_owned_in_the_same_language_only(self):
        status, headers, out = self.owned("jane", [HUNGER, PANEM, "bad"])
        self.assertEqual((status, headers.get("cache-control")), (200, "no-store"))
        self.assertEqual(out["admin"], False)
        self.assertEqual(out["books"][PANEM], {"owned": False}, "German edition: we only have another German book")
        self.assertEqual(out["books"][HUNGER], {"owned": True, "id": "li_hg", "title": "The Hunger Games", "narrator": "Carolyn McCormick", "language": "EN",
                                                "library": "[EN] Audiobooks", "link": "https://audiobookshelf.holy-grail.ch/item/li_hg", "abs": True, "text": self.TEXT})
        self.assertNotIn("bad", out["books"])

    def test_link_is_the_library_page_without_abs_access(self):
        for user in ("kim", "nobody"):
            book = self.owned(user, [HUNGER])[2]["books"][HUNGER]
            self.assertEqual((book["link"], book["abs"]), ("/_hg/library/?q=The%20Hunger%20Games", False), user)

    def test_admin_flag(self):
        self.assertEqual(self.owned("jane", [HUNGER], groups="streaming-requesters|streaming-admins")[2]["admin"], True)

    def test_audible_is_asked_once_per_asin(self):
        self.owned("jane", [HUNGER])
        self.owned("jane", [HUNGER])
        self.assertLessEqual(len([c for c in self.svc.audible.calls if c.route.endswith(HUNGER)]), 1)

    def test_owned_book_is_refused_before_abr_is_asked(self):
        for uri in (f"/api/requests/{HUNGER}", f"/request/hx-add/{HUNGER}", f"/api/requests/{HUNGER}?region=us"):
            status, headers = self.gate(uri)
            self.assertEqual(status, 401, uri)
            self.assertEqual(json.loads(headers["x-owned-json"]), self.TEXT)
        self.assertEqual(self.svc.abr.named("GET", "/api/requests"), [], "the quota is not even asked")

    def test_not_owned_goes_on_to_the_quota(self):
        self.assertEqual(self.gate(f"/api/requests/{PANEM}")[0], 204)
        self.svc.abr.wishlist = [wish(f"B{i}", f"T{i}", "jane", time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime())) for i in range(5)]
        self.assertEqual(self.gate(f"/api/requests/{PANEM}")[0], 403)

    def test_admins_need_the_confirmation(self):
        admin = "streaming-requesters|streaming-admins"
        self.assertEqual(self.gate(f"/request/hx-add/{HUNGER}", groups=admin)[0], 401)
        self.assertEqual(self.gate(f"/request/hx-add/{HUNGER}?confirm_owned=1", groups=admin)[0], 204)
        self.assertEqual(self.gate(f"/request/hx-add/{HUNGER}?confirm_owned=1")[0], 401, "the flag alone does nothing for a normal user")
        self.assertIn("(admin) requests anyway", self.svc.log_text())

    def test_manual_requests_by_body(self):
        json_body = {"title": "The Hunger Games", "author": "Suzanne Collins"}
        status, headers = self.gate("/api/requests/manual", verb="POST", body=json_body, ctype="application/json")
        self.assertEqual((status, json.loads(headers["x-owned-json"])), (401, self.TEXT))
        form = urllib.parse.urlencode({"title": "The Hunger Games (Unabridged)", "author": "Suzanne Collins"}).encode()
        self.assertEqual(self.gate("/search/manual/hx-add", verb="POST", body=form, ctype="application/x-www-form-urlencoded")[0], 401)
        other = urllib.parse.urlencode({"title": "Some Other Book", "author": "Suzanne Collins"}).encode()
        self.assertEqual(self.gate("/search/manual/hx-add", verb="POST", body=other, ctype="application/x-www-form-urlencoded")[0], 204)
        self.assertEqual(self.gate("/search/manual/hx-add?id=5", verb="POST", body=form, ctype="application/x-www-form-urlencoded")[0], 204, "editing a manual request")

    def test_reads_and_deletes_pass(self):
        self.assertEqual(self.gate(f"/api/requests/{HUNGER}", method="DELETE")[0], 204)
        self.assertEqual(self.gate(f"/api/requests/{HUNGER}", method="GET")[0], 204)

    def test_only_books_proxy_may_ask(self):
        self.assertEqual(self.svc.request("GET", f"/owned?asin={HUNGER}", peer="other")[0], 403)
        self.assertEqual(self.svc.request("GET", "/gate", peer="other")[0], 403)
        self.assertEqual(self.svc.request("POST", "/gate", peer="abr", body={"title": "x"})[0], 403)


@unittest.skipIf(harness.LEGACY, "Rust only: the Python has no library check")
class LibraryCheckAbsDown(ServiceTest):
    ENV = {"ABS_URL": "http://127.0.0.1:1"}

    def test_page_data_502_and_requests_fall_through_to_the_quota(self):
        self.svc.abr.wishlist = []
        status, _, out = self.svc.json("GET", f"/owned?asin={HUNGER}", peer="proxy", headers={"X-authentik-username": "jane"})
        self.assertEqual((status, out), (502, {"admin": False, "books": {}}))
        headers = {"X-Original-Method": "POST", "X-Original-URI": f"/api/requests/{HUNGER}", "X-authentik-username": "jane"}
        self.assertEqual(self.svc.request("GET", "/gate", peer="proxy", headers=headers)[0], 204)


ORIGIN = "https://books.holy-grail.ch"


@unittest.skipIf(harness.LEGACY, "reports exist only in the Rust importer")
class Reports(ServiceTest):
    """Problem reports (spec docs/specs/audiobook-problem-reports.md): access by the viewer's ABS account, callers, origin, book details from ABS."""

    @classmethod
    def prepare(cls, svc):
        svc.abs.users = [abs_user("jane", all_libs=False, libs=["en"]), abs_user("bob"), abs_user("local", oidc=False), abs_user("boss")]
        svc.abs.items = {"en": [abs_item("li_1", title="Real Title")] + [abs_item(f"li_x{i}") for i in range(6)], "de": [abs_item("li_4", lib="de")]}

    def setUp(self):
        super().setUp()
        (self.svc.data / "reports.json").unlink(missing_ok=True)

    def post(self, path, body, user="jane", groups="streaming-requesters", peer="proxy", origin=ORIGIN, ctype="application/json"):
        headers = {"X-authentik-username": user, "X-authentik-groups": groups}
        if origin:
            headers["Origin"] = origin
        if ctype:
            headers["Content-Type"] = ctype
        return self.svc.json("POST", path, peer=peer, body=body, headers=headers)

    def get(self, user="jane", groups="streaming-requesters", peer="proxy"):
        return self.svc.json("GET", "/reports", peer=peer, headers={"X-authentik-username": user, "X-authentik-groups": groups})

    def test_report_on_a_visible_book_takes_details_from_abs(self):
        status, _, out = self.post("/reports", {"item": "li_1", "reason": "cover", "note": "blurry", "title": "Forged", "author": "Nobody"})
        self.assertEqual(status, 201, out)
        self.assertEqual((out["title"], out["author"], out["library"], out["status"]), ("Real Title", "Jane Doe", "[EN] Audiobooks", "open"))
        status, headers, listed = self.get()
        self.assertEqual(status, 200)
        self.assertEqual(headers.get("cache-control"), "no-store")
        self.assertEqual([r["item"] for r in listed["reports"]], ["li_1"])
        self.assertEqual(listed["admin"], False)
        self.assertTrue((self.svc.data / "reports.json").exists())

    def test_book_the_viewer_may_not_open_or_no_linked_account(self):
        self.assertEqual(self.post("/reports", {"item": "li_4", "reason": "cover"})[0], 403)
        self.assertEqual(self.post("/reports", {"item": "li_9", "reason": "cover"})[0], 403)
        self.assertEqual(self.post("/reports", {"item": "li_1", "reason": "cover"}, user="local")[0], 403)
        self.assertEqual(self.post("/reports", {"item": "li_1", "reason": "cover"}, user="nobody")[0], 403)
        self.assertFalse((self.svc.data / "reports.json").exists())

    def test_only_books_proxy_may_call(self):
        self.assertEqual(self.svc.request("GET", "/reports", peer="other", headers={"X-authentik-username": "jane"})[0], 403)
        headers = {"X-authentik-username": "jane", "Origin": ORIGIN, "Content-Type": "application/json"}
        for path in ("/reports", "/reports/edit", "/reports/delete", "/reports/status"):
            self.assertEqual(self.svc.request("POST", path, peer="other", body={"item": "li_1", "reason": "cover"}, headers=headers)[0], 403, path)

    def test_origin_and_json_are_required(self):
        self.assertEqual(self.post("/reports", {"item": "li_1", "reason": "cover"}, origin=None)[0], 403)
        self.assertEqual(self.post("/reports", {"item": "li_1", "reason": "cover"}, origin="https://evil.example")[0], 403)
        self.assertEqual(self.post("/reports", {"item": "li_1", "reason": "cover"}, ctype="text/plain")[0], 415)
        status, _, out = self.post("/reports", b"{nope")
        self.assertEqual((status, out), (400, {"error": "json"}))
        self.assertFalse((self.svc.data / "reports.json").exists())

    def test_limit_duplicate_and_admin_flow_over_http(self):
        status, _, first = self.post("/reports", {"item": "li_1", "reason": "audio", "position": "12:40"})
        self.assertEqual(status, 201)
        status, _, out = self.post("/reports", {"item": "li_1", "reason": "cover"}, user="bob")
        self.assertEqual((status, out["error"], out["existing"]["status"]), (409, "open", "open"))
        self.assertEqual(self.get(user="bob")[2]["reports"], [])
        status, _, out = self.post("/reports/status", {"id": first["id"], "status": "fixed", "reply": "x"}, user="bob")
        self.assertEqual(status, 403)
        status, _, all_ = self.get(user="boss", groups="streaming-requesters|streaming-admins")
        self.assertEqual((all_["admin"], [r["id"] for r in all_["reports"]]), (True, [first["id"]]))
        status, _, out = self.post("/reports/status", {"id": first["id"], "status": "fixed", "reply": "Replaced"}, user="boss", groups="streaming-admins")
        self.assertEqual((status, out["status"]), (200, "fixed"))
        mine = self.get()[2]["reports"][0]
        self.assertEqual((mine["status"], mine["reply"]), ("fixed", "Replaced"))
        self.assertEqual(self.post("/reports/edit", {"id": first["id"], "reason": "cover"})[0], 409)
        self.assertEqual(self.post("/reports/delete", {"id": first["id"]})[0], 409)

    def test_sixth_report_of_the_day_is_429(self):
        for i in range(5):
            self.assertEqual(self.post("/reports", {"item": f"li_x{i}", "reason": "cover"}, user="bob")[0], 201, i)
        status, _, out = self.post("/reports", {"item": "li_x5", "reason": "cover"}, user="bob")
        self.assertEqual((status, out), (429, {"error": "limit"}))

    def test_corrupt_store_is_a_500_and_kept(self):
        p = self.svc.data / "reports.json"
        p.write_text("{broken")
        self.assertEqual(self.post("/reports", {"item": "li_1", "reason": "cover"})[0], 500)
        self.assertEqual(self.get()[0], 500)
        self.assertEqual(p.read_text(), "{broken")
