#!/usr/bin/env python3
"""Are all Django migrations applied? Runs `ak migrate --check --plan` (read-only) in an Authentik container.

Usage: migration-state.py [container]   (default authentik-worker)
Prints "applied", "pending <n>: <first migrations>" or "error: <last line>"; exit 0 applied, 1 pending, 2 error.
"""
import re
import subprocess
import sys

EXIT = {"applied": 0, "pending": 1, "error": 2}
MIGRATION = re.compile(r"^[a-z0-9_]+\.\d{4}_\w+$")


def classify(rc, output):
    lines = [line for line in output.splitlines() if not line.startswith("{")]
    if "Traceback" in output or rc not in (0, 1):
        return "error", []
    if rc == 0 and any(line.strip() == "No planned migration operations." for line in lines):
        return "applied", []
    pending = [line for line in lines if MIGRATION.match(line)]
    if rc == 1 and "Planned operations:" in lines and pending:
        return "pending", pending
    return "error", []


def main(argv):
    container = argv[1] if len(argv) > 1 else "authentik-worker"
    try:
        p = subprocess.run(["docker", "exec", container, "ak", "migrate", "--check", "--plan"], capture_output=True, text=True, timeout=120)
        rc, out = p.returncode, p.stdout + p.stderr
    except subprocess.TimeoutExpired:
        rc, out = 124, "timeout after 120 s"
    state, pending = classify(rc, out)
    if state == "applied":
        print("applied")
    elif state == "pending":
        print(f"pending {len(pending)}: {' '.join(pending[:3])}")
    else:
        tail = [line for line in out.splitlines() if line.strip() and not line.startswith("{")]
        print(f"error: rc={rc} {tail[-1][:160] if tail else ''}")
    return EXIT[state]


if __name__ == "__main__":
    sys.exit(main(sys.argv))
