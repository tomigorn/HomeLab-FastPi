#!/usr/bin/env python3
"""Tests for lt-token.py. Run: python3 test_lt_token.py"""
import importlib.util
import os
import re
import tempfile
import unittest
from pathlib import Path

BASE = """http:
  routers:
    languagetool-token-Anna-Laptop:
      rule: "Host(`lt.example.net`) && PathPrefix(`/lt-aaaa`)"
      entryPoints: ["langtool"]
      priority: 5
      service: languagetool
      middlewares:
        - languagetool-token-strip-Anna-Laptop
        - languagetool-secure-headers
      tls:
        certResolver: le

  middlewares:
    languagetool-token-strip-Anna-Laptop:
      replacePathRegex:
        regex: "^/lt-aaaa/(?:api/)?(?:v2/)?(.*)"
        replacement: "/v2/$1"
"""


def load(path):
    os.environ["LT_TOKEN_FILE"] = str(path)
    os.environ["LT_BACKUP_DIR"] = str(path.parent / "backups")
    os.environ["LT_HOST"] = "lt.example.net"
    spec = importlib.util.spec_from_file_location("lt", Path(__file__).parent / "lt-token.py")
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


class LtToken(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.file = Path(self.dir.name) / "languagetool-token.yml"
        self.file.write_text(BASE)
        self.file.chmod(0o640)
        self.lt = load(self.file)

    def tearDown(self):
        self.dir.cleanup()

    def test_add_prints_url_and_adds_router_and_middleware(self):
        url = self.lt.add("Filip-LinuxLaptop")
        m = re.fullmatch(r"https://lt\.example\.net/lt-([0-9a-f]{64})", url)
        self.assertTrue(m)
        text = self.file.read_text()
        self.assertEqual(self.lt.labels(text), ["Anna-Laptop", "Filip-LinuxLaptop"])
        self.assertIn(f"PathPrefix(`/lt-{m.group(1)}`)", text)
        self.assertIn(f'regex: "^/lt-{m.group(1)}/', text)
        self.assertLess(text.index("languagetool-token-Filip-LinuxLaptop:"), text.index("\n  middlewares:\n"))
        self.assertGreater(text.index("languagetool-token-strip-Filip-LinuxLaptop:"), text.index("\n  middlewares:\n"))

    def test_add_keeps_permissions_and_writes_private_backup(self):
        self.lt.add("Filip-LinuxLaptop")
        self.assertEqual(self.file.stat().st_mode & 0o777, 0o640)
        self.assertEqual(sorted(p.name for p in Path(self.dir.name).iterdir()), ["backups", "languagetool-token.yml"])
        baks = list((Path(self.dir.name) / "backups").glob("languagetool-token.yml.*"))
        self.assertEqual(len(baks), 1)
        self.assertEqual(baks[0].stat().st_mode & 0o777, 0o600)
        self.assertEqual(baks[0].read_text(), BASE)

    def test_write_keeps_the_group_traefik_reads_with(self):
        calls = []
        real_chown = self.lt.os.chown
        def chown(path, uid, gid):
            calls.append((os.path.basename(path), uid, gid))
            raise PermissionError
        sudo = []
        self.lt.os.chown = chown
        self.lt.subprocess.run = lambda args, **kw: sudo.append(args)
        try:
            self.lt.quiet()
        finally:
            self.lt.os.chown = real_chown
        gid = self.file.stat().st_gid
        self.assertEqual(len(calls), 1)
        self.assertRegex(calls[0][0], r"^\.languagetool-token\..+\.tmp$")
        self.assertEqual(calls[0][1:], (-1, gid))
        self.assertEqual(sudo, [["sudo", "-n", "chgrp", str(gid), str(self.file.parent / calls[0][0])]])

    def test_temp_file_is_private_until_it_replaces_the_file(self):
        modes = []
        real_chown = self.lt.os.chown
        def chown(path, uid, gid):
            modes.append(os.stat(path).st_mode & 0o777)
        self.lt.os.chown = chown
        try:
            self.lt.add("Filip-LinuxLaptop")
        finally:
            self.lt.os.chown = real_chown
        self.assertEqual(modes, [0o600])
        self.assertEqual(self.file.stat().st_mode & 0o777, 0o640)

    def test_failed_write_leaves_no_temp_file(self):
        real_replace = self.lt.os.replace
        def boom(a, b):
            raise OSError("disk full")
        self.lt.os.replace = boom
        try:
            with self.assertRaises(OSError):
                self.lt.add("Filip-LinuxLaptop")
        finally:
            self.lt.os.replace = real_replace
        self.assertEqual(sorted(p.name for p in Path(self.dir.name).iterdir()), ["backups", "languagetool-token.yml"])
        self.assertEqual(self.file.read_text(), BASE)

    def test_add_without_home_ddns_refuses_and_leaves_the_file(self):
        os.environ.pop("LT_HOST")
        os.environ["HOME_DDNS_ENV"] = str(Path(self.dir.name) / "missing.env")
        try:
            with self.assertRaises(SystemExit) as e:
                self.lt.add("Filip-LinuxLaptop")
        finally:
            os.environ.pop("HOME_DDNS_ENV")
            os.environ["LT_HOST"] = "lt.example.net"
        self.assertIn("HOME_DDNS", str(e.exception))
        self.assertEqual(self.file.read_text(), BASE)

    def test_host_comes_from_the_ddns_env_file(self):
        os.environ.pop("LT_HOST")
        env = Path(self.dir.name) / "ddns.env"
        env.write_text("NOIP_HOSTNAMES=a,b\nHOME_DDNS=home.example.net\n")
        os.environ["HOME_DDNS_ENV"] = str(env)
        try:
            url = self.lt.add("Filip-LinuxLaptop")
        finally:
            os.environ.pop("HOME_DDNS_ENV")
            os.environ["LT_HOST"] = "lt.example.net"
        self.assertTrue(url.startswith("https://home.example.net/lt-"))
        self.assertIn("Host(`home.example.net`) && PathPrefix(`/lt-", self.file.read_text())

    def test_tokens_are_unique(self):
        a = self.lt.add("Filip-LinuxLaptop")
        b = self.lt.add("Filip-Phone")
        self.assertNotEqual(a, b)

    def test_duplicate_and_bad_labels_are_refused(self):
        for bad in ["Anna-Laptop", "filip", "Filip Laptop", "Filip-", "../x-y"]:
            with self.assertRaises(SystemExit, msg=bad):
                self.lt.add(bad)
        self.assertEqual(self.file.read_text(), BASE)

    def test_list_never_shows_tokens(self):
        self.lt.add("Filip-LinuxLaptop")
        self.assertEqual(self.lt.labels(self.file.read_text()), ["Anna-Laptop", "Filip-LinuxLaptop"])

    def test_remove_deletes_both_blocks_only(self):
        self.lt.add("Filip-LinuxLaptop")
        self.lt.remove("Filip-LinuxLaptop")
        text = self.file.read_text()
        self.assertNotIn("Filip", text)
        self.assertEqual(self.lt.labels(text), ["Anna-Laptop"])
        self.assertIn("languagetool-token-strip-Anna-Laptop:", text)
        with self.assertRaises(SystemExit):
            self.lt.remove("Nobody-Here")

    def test_new_router_is_not_access_logged(self):
        self.lt.add("Filip-LinuxLaptop")
        block = self.file.read_text().split("languagetool-token-Filip-LinuxLaptop:\n")[1].split("\n\n")[0]
        self.assertIn("      observability:\n        accessLogs: false\n", block)

    def test_quiet_adds_observability_to_old_routers_once(self):
        self.assertEqual(self.lt.quiet(), 1)
        text = self.file.read_text()
        self.assertEqual(text.count("accessLogs: false"), 1)
        self.assertEqual(self.lt.labels(text), ["Anna-Laptop"])
        self.assertNotIn("accessLogs", text.split("\n  middlewares:\n")[1])
        self.assertEqual(self.lt.quiet(), 0)
        self.assertEqual(self.file.read_text(), text)


if __name__ == "__main__":
    unittest.main()
