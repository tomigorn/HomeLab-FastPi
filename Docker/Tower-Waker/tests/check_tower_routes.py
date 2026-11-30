#!/usr/bin/env python3
"""Every Traefik router whose service is on tower must run a tower wake gate or a hard deny. Usage: check_tower_routes.py [dynamic dir]"""
import glob
import os
import sys
from urllib.parse import urlparse

import yaml

TOWER = "192.168.1.101"
GUARDS = {"tower-wake", "tower-wake-public", "nextcloud-wake", "nextcloud-deny"}
DYNAMIC = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../Traefik/traefik/dynamic")


def main(d):
    routers, services = {}, {}
    for path in sorted(glob.glob(os.path.join(d, "*.yml"))):
        with open(path) as f:
            http = (yaml.safe_load(f) or {}).get("http") or {}
        routers.update(http.get("routers") or {})
        services.update(http.get("services") or {})
    tower = {n for n, s in services.items()
             if any(urlparse(srv.get("url", "")).hostname == TOWER for srv in ((s or {}).get("loadBalancer") or {}).get("servers") or [])}
    bare = lambda n: n.split("@")[0]
    mine = {n: r for n, r in routers.items() if bare(r.get("service", "")) in tower}
    if not mine:
        print("no tower routers found")
        return 1
    bad = sorted(n for n, r in mine.items() if not {bare(m) for m in r.get("middlewares") or []} & GUARDS)
    if bad:
        print("unguarded tower routers: " + " ".join(bad))
        return 1
    print(f"ok {len(mine)} tower routers gated")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else DYNAMIC))
