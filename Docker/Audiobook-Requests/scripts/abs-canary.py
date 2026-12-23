#!/usr/bin/env python3
"""The SSO canary's Audiobookshelf account for the problem-report browser test: show it, or limit it to the EN library (so a DE book is one it may not open).
Usage: sudo python3 -I scripts/abs-canary.py show|limit-en|de-item  (de-item: the id of one book in the DE library)   (reads the importer's ABS key, admin; never prints it)"""
import json
import sys
import urllib.request
from pathlib import Path

ABS = "https://audiobookshelf.holy-grail.ch"
KEY = (Path(__file__).resolve().parent.parent / "secrets" / "abs_api_key").read_text().strip()
USER = "canary-test"


def api(method, path, body=None):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(ABS + path, data=data, method=method, headers={"Authorization": "Bearer " + KEY, "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=15) as r:
        return json.load(r)


def canary():
    return next((u for u in api("GET", "/api/users")["users"] if u["username"] == USER), None)


def main(action):
    if action == "de-item":
        de = next(lib["id"] for lib in api("GET", "/api/libraries")["libraries"] if lib["name"].startswith("[DE]"))
        print(api("GET", f"/api/libraries/{de}/items?limit=1&minified=1")["results"][0]["id"])
        return 0
    u = canary()
    if u is None:
        print("ABS_CANARY none")
        return 1
    if action == "limit-en":
        en = [lib["id"] for lib in api("GET", "/api/libraries")["libraries"] if lib["name"].startswith("[EN]")]
        perms = dict(u["permissions"], accessAllLibraries=False)
        api("PATCH", f"/api/users/{u['id']}", {"permissions": perms, "librariesAccessible": en})
        u = canary()
    print("ABS_CANARY type=%s oidc=%s allLibs=%s libs=%d" % (u["type"], u.get("hasOpenIDLink"), u["permissions"]["accessAllLibraries"], len(u["librariesAccessible"])))
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2 or sys.argv[1] not in ("show", "limit-en", "de-item"):
        print(__doc__)
        sys.exit(2)
    sys.exit(main(sys.argv[1]))
