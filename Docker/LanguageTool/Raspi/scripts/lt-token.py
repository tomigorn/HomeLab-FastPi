#!/usr/bin/env python3
"""Personal LanguageTool access links (README "Install and new users").
  lt-token.py add <Person-Device>   create a link, prints the URL once
  lt-token.py list                  labels only, never tokens
  lt-token.py remove <Person-Device>
  lt-token.py quiet                 turn the access log off for routers made before that was the default
Edits the gitignored Traefik/traefik/dynamic/languagetool-token.yml (Traefik reloads it by itself)."""
import os
import re
import secrets
import shutil
import subprocess
import sys
import tempfile
import time

FILE = os.environ.get("LT_TOKEN_FILE", "/home/pi/Projects/Docker/Traefik/traefik/dynamic/languagetool-token.yml")
BACKUP_DIR = os.environ.get("LT_BACKUP_DIR", "/home/pi/backups/languagetool-token")
LABEL_RE = re.compile(r"^[A-Za-z0-9]+(-[A-Za-z0-9]+)+$")
MW_HEADER = "\n  middlewares:\n"


def host():
    """LT_HOST, else HOME_DDNS from Docker/DDNS/.env (the home DDNS name is not in this public repo)."""
    if os.environ.get("LT_HOST"):
        return os.environ["LT_HOST"]
    path = os.environ.get("HOME_DDNS_ENV", "/home/pi/Projects/Docker/DDNS/.env")
    try:
        with open(path) as f:
            for line in f:
                if line.startswith("HOME_DDNS=") and line.split("=", 1)[1].strip():
                    return line.split("=", 1)[1].strip()
    except OSError:
        pass
    raise SystemExit(f"HOME_DDNS not set: add it to {path} or set LT_HOST")


def router(label, token, host):
    return f"""
    languagetool-token-{label}:
      rule: "Host(`{host}`) && PathPrefix(`/lt-{token}`)"
      entryPoints: ["langtool"]
      priority: 5
      service: languagetool
      middlewares:
        - languagetool-token-strip-{label}
        - languagetool-secure-headers
      observability:
        accessLogs: false
      tls:
        certResolver: le
"""
QUIET = "      observability:\n        accessLogs: false\n"


def middleware(label, token):
    return f"""    languagetool-token-strip-{label}:
      replacePathRegex:
        regex: "^/lt-{token}/(?:api/)?(?:v2/)?(.*)"
        replacement: "/v2/$1"
"""


def labels(text):
    return re.findall(r"^    languagetool-token-(?!strip-)([A-Za-z0-9-]+):$", text, re.M)


def _write(text):
    os.makedirs(BACKUP_DIR, mode=0o700, exist_ok=True)
    bak = os.path.join(BACKUP_DIR, f"languagetool-token.yml.{time.strftime('%Y%m%d-%H%M%S')}")
    shutil.copy2(FILE, bak)
    os.chmod(bak, 0o600)
    st = os.stat(FILE)
    fd, tmp = tempfile.mkstemp(dir=os.path.dirname(FILE), prefix=".languagetool-token.", suffix=".tmp")
    try:
        with os.fdopen(fd, "w") as f:
            f.write(text)
        try:
            os.chown(tmp, -1, st.st_gid)
        except PermissionError:
            # Traefik reads the 0640 file through its own group, which pi is not in.
            subprocess.run(["sudo", "-n", "chgrp", str(st.st_gid), tmp], check=True)
        os.chmod(tmp, st.st_mode & 0o777)
        os.replace(tmp, FILE)
    except BaseException:
        if os.path.exists(tmp):
            os.unlink(tmp)
        raise


def add(label):
    if not LABEL_RE.match(label):
        raise SystemExit(f"label must look like Person-Device or Person-Device-Client, got {label!r}")
    text = open(FILE).read()
    if label in labels(text):
        raise SystemExit(f"{label} already has a link (remove it first to replace it)")
    if MW_HEADER not in text:
        raise SystemExit(f"{FILE}: no 'middlewares:' section found")
    h = host()
    token = secrets.token_hex(32)
    text = text.replace(MW_HEADER, router(label, token, h) + MW_HEADER, 1).rstrip("\n") + "\n" + middleware(label, token)
    _write(text)
    return f"https://{h}/lt-{token}"


def remove(label):
    text = open(FILE).read()
    if label not in labels(text):
        raise SystemExit(f"{label}: no such link")
    block = r"^    languagetool-token-{}{}:\n(?:      .*\n)+"
    text = re.sub(block.format("", re.escape(label)), "", text, flags=re.M)
    text = re.sub(block.format("strip-", re.escape(label)), "", text, flags=re.M)
    text = re.sub(r"\n{3,}", "\n\n", text)
    _write(text)


def quiet():
    """The token is in the path: without this every request writes a working token to the access log."""
    text = open(FILE).read()
    routers, sep, rest = text.partition(MW_HEADER)
    pattern = re.compile(r"(^    languagetool-token-(?!strip-)[A-Za-z0-9-]+:\n(?:      .*\n)+?)(      tls:\n)", re.M)
    count = 0

    def fix(m):
        nonlocal count
        if "accessLogs:" in m.group(1):
            return m.group(0)
        count += 1
        return m.group(1) + QUIET + m.group(2)

    routers = pattern.sub(fix, routers)
    if count:
        _write(routers + sep + rest)
    return count


def main(argv):
    if argv[:1] == ["list"]:
        print("\n".join(labels(open(FILE).read())))
    elif argv[:1] == ["add"] and len(argv) == 2:
        print(add(argv[1]))
    elif argv[:1] == ["quiet"]:
        print(f"{quiet()} router(s) changed")
    elif argv[:1] == ["remove"] and len(argv) == 2:
        remove(argv[1])
        print(f"removed {argv[1]}")
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
