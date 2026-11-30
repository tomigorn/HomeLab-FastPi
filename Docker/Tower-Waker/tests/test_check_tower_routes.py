#!/usr/bin/env python3
"""Tests for check_tower_routes.py. Usage: python3 tests/test_check_tower_routes.py"""
import os
import subprocess
import sys
import tempfile
import unittest

CHECK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "check_tower_routes.py")

SERVICES = """
  services:
    nextcloud:
      loadBalancer:
        servers:
          - url: "http://192.168.1.101:8080"
    waker:
      loadBalancer:
        servers:
          - url: "http://192.168.1.2:9002"
"""


def run(files):
    with tempfile.TemporaryDirectory() as d:
        for name, text in files.items():
            with open(os.path.join(d, name), "w") as f:
                f.write(text)
        p = subprocess.run([sys.executable, CHECK, d], capture_output=True, text=True)
        return p.returncode, p.stdout.strip()


class CheckTowerRoutes(unittest.TestCase):
    def test_gated_and_denied_routers_pass(self):
        rc, out = run({"nc.yml": "http:\n  routers:\n    nc:\n      service: nextcloud\n      middlewares: [local-networks@file, nextcloud-wake]\n"
                                 "    deny:\n      service: nextcloud\n      middlewares: [nextcloud-deny]\n"
                                 "    page:\n      service: waker\n" + SERVICES})
        self.assertEqual((rc, out), (0, "ok 2 tower routers gated"))

    def test_router_without_gate_fails(self):
        rc, out = run({"nc.yml": "http:\n  routers:\n    nc:\n      service: nextcloud\n      middlewares: [nextcloud-wake]\n" + SERVICES,
                       "other.yml": "http:\n  routers:\n    raw:\n      service: nextcloud@file\n      middlewares: [authentik@file]\n"})
        self.assertEqual((rc, out), (1, "unguarded tower routers: raw"))

    def test_service_in_another_file_and_chain_gate(self):
        rc, out = run({"a.yml": "http:\n  routers:\n    x:\n      service: tower-app\n      middlewares: [tower-wake-public@file]\n",
                       "b.yml": "http:\n  services:\n    tower-app:\n      loadBalancer:\n        servers:\n          - url: http://192.168.1.101:9000\n"})
        self.assertEqual((rc, out), (0, "ok 1 tower routers gated"))

    def test_no_tower_router_is_an_error(self):
        rc, out = run({"a.yml": "http:\n  routers: {}\n"})
        self.assertEqual((rc, out), (1, "no tower routers found"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
