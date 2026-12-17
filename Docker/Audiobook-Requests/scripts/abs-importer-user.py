#!/usr/bin/env python3
"""Sets the ABS permissions of the importer's user: update + upload (author photos), nothing else. Idempotent; run on fastpi."""
import json
import subprocess
import sys
import urllib.request

ABS = "https://audiobookshelf.holy-grail.ch"
USER = "audiobook-importer"
WANT = {"update": True, "upload": True, "download": False, "delete": False}


def call(method, path, key, body=None):
    req = urllib.request.Request(ABS + path, method=method, data=None if body is None else json.dumps(body).encode(),
                                 headers={"Authorization": f"Bearer {key}", "Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.load(r)


def main():
    key = subprocess.run(["sudo", "cat", "/home/pi/Projects/Docker/Audiobook-Requests/secrets/abs_api_key"], check=True, capture_output=True, text=True).stdout.strip()
    users = call("GET", "/api/users", key)["users"]
    user = next((u for u in users if u["username"] == USER), None)
    if not user:
        sys.exit(f"no ABS user {USER}")
    perms = {**user["permissions"], **WANT}
    if perms != user["permissions"]:
        call("PATCH", f"/api/users/{user['id']}", key, {"permissions": perms})
    now = next(u for u in call("GET", "/api/users", key)["users"] if u["username"] == USER)["permissions"]
    print({k: now.get(k) for k in ("download", "update", "delete", "upload")})
    if any(now.get(k) != v for k, v in WANT.items()):
        sys.exit("permissions not as wanted")


main()
