#!/usr/bin/env python3
"""Telegram alert when Prowlarr's MyAnonamouse indexer has been down for more than 6 hours, and a note when it is back.

Usage: mam-watch.py                  one pass (the mouse-mam-watch.timer runs it every 10 min)
       mam-watch.py --check          show MAM's state from the live Prowlarr, send and change nothing (exit 1 when down)
       mam-watch.py --fixture FILE   judge a JSON file {"indexers": [...], "statuses": [...]} instead of Prowlarr; messages go to stdout only
       mam-watch.py --state FILE     state file (default: $STATE_DIRECTORY/state.json); --now EPOCH: pretend it is that time
       mam-watch.py --help
"""
import html
import json
import os
import re
import subprocess
import sys
import time
import urllib.error
import urllib.request
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

INDEXER = "MyAnonamouse"
PROWLARR = os.environ.get("MAM_WATCH_PROWLARR", "http://10.24.32.2:9697/api/v1")  # prowlarr-gate: API paths need the key
CONTAINER = "prowlarr_mouse"
THRESHOLD = 6 * 3600
STATE_FILE = Path(os.environ.get("STATE_DIRECTORY", "/var/lib/mouse-mam-watch")) / "state.json"
NOTIFY = Path(__file__).resolve().parents[2] / "_global" / "scripts" / "notify.sh"
README = "Docker/mouse/README.md"


@dataclass
class Assessment:
    down: bool
    since: float | None
    reason: str


def parse_ts(value):
    """Prowlarr's ISO time ('2026-12-06T10:00:00.1234567Z', 7 fraction digits) as epoch seconds, None when unset or unreadable."""
    if not value:
        return None
    m = re.match(r"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(\.\d+)?(Z|[+-]\d\d:\d\d)?$", value)
    if not m:
        return None
    frac = (m.group(2) or "")[:7]
    try:
        dt = datetime.fromisoformat(m.group(1) + frac + (m.group(3) or "+00:00").replace("Z", "+00:00"))
    except ValueError:
        return None
    return dt.timestamp()


def assess(indexers, statuses, now):
    """Is MAM down: missing, switched off, disabled till later, escalated or with a failure on record. `since` is Prowlarr's initial failure."""
    mam = next((i for i in indexers if i.get("name") == INDEXER), None)
    if mam is None:
        return Assessment(True, None, "indexer not found in Prowlarr")
    if not mam.get("enable", True):
        return Assessment(True, None, "indexer is switched off")
    st = next((s for s in statuses if s.get("indexerId") == mam.get("id")), {})
    till, level, initial = parse_ts(st.get("disabledTill")), st.get("escalationLevel") or 0, parse_ts(st.get("initialFailure"))
    if till is not None and till > now:
        return Assessment(True, initial, f"Prowlarr paused it till {time.strftime('%d.%m. %H:%M', time.localtime(till))} (failure level {level})")
    if level > 0 or initial is not None:
        return Assessment(True, initial, f"failing, failure level {level}")
    return Assessment(False, None, "")


def hours(seconds):
    return f"{seconds / 3600:.0f} h"


def alert_message(a, now):
    lines = [f"down for {hours(now - a.since)} ({html.escape(a.reason)})" if a.since else html.escape(a.reason),
             f"fix: renew the MAM session and clear Prowlarr's cookie cache, row \"New MAM session\" in {README}",
             "check: python3 " + str(Path(__file__).resolve()) + " --check"]
    return f"🔴 <b>mouse: {INDEXER} down for more than 6 h</b>\n\n" + "\n".join("• " + x for x in lines)


def recovery_message(since, now):
    return f"🟢 <b>mouse: {INDEXER} is back</b>\n\n• was down for {hours(now - since)}"


def decide(a, state, now):
    """(messages, new state). State: since (down since), alerted (the 6 h alert went out)."""
    if not a.down:
        msgs = [recovery_message(state.get("since", now), now)] if state.get("alerted") else []
        return msgs, {}
    since = min(x for x in (a.since, state.get("since"), now) if x is not None)
    new = {"since": since, "alerted": state.get("alerted", False), "reason": a.reason}
    if not new["alerted"] and now - since > THRESHOLD:
        new["alerted"] = True
        return [alert_message(Assessment(True, since, a.reason), now)], new
    return [], new


def api_key():
    out = subprocess.run(["docker", "exec", CONTAINER, "sed", "-n", r"s:.*<ApiKey>\(.*\)</ApiKey>.*:\1:p", "/config/config.xml"],
                         capture_output=True, text=True, timeout=60)
    key = out.stdout.strip()
    if not key:
        raise OSError("no API key in config.xml of " + CONTAINER)
    return key


def fetch(key, path):
    req = urllib.request.Request(PROWLARR + path, headers={"X-Api-Key": key})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def load_json(path, default):
    try:
        return json.loads(Path(path).read_text())
    except (OSError, ValueError):
        return default


def save_state(path, state):
    path = Path(path)
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(state, indent=1, sort_keys=True))
    tmp.replace(path)


def log(msg):
    print(msg, flush=True)


def send(msg):
    return subprocess.run([str(NOTIFY), "action", msg]).returncode == 0


def main(argv):
    if argv in (["-h"], ["--help"]):
        print(__doc__.strip())
        return 0
    opts, check, i = {}, False, 0
    while i < len(argv):
        a = argv[i]
        if a == "--check":
            check = True
        elif a in ("--fixture", "--state", "--now") and i + 1 < len(argv):
            opts[a], i = argv[i + 1], i + 1
        else:
            print(f"unknown argument: {a}\nhint: mam-watch.py --help", file=sys.stderr)
            return 2
        i += 1
    now = float(opts.get("--now", time.time()))
    try:
        if "--fixture" in opts:
            data = load_json(opts["--fixture"], {})
            indexers, statuses = data.get("indexers", []), data.get("statuses", [])
        else:
            key = api_key()
            indexers, statuses = fetch(key, "/indexer"), fetch(key, "/indexerstatus")
    except (OSError, ValueError, subprocess.TimeoutExpired) as e:
        log(f"prowlarr unreachable ({type(e).__name__}), state unchanged")
        return 0
    a = assess(indexers, statuses, now)
    if check:
        log(f"{INDEXER}: " + (f"DOWN, {a.reason}" + (f", since {hours(now - a.since)} ago" if a.since else "") if a.down else "healthy"))
        return 1 if a.down else 0
    state_file = Path(opts.get("--state", STATE_FILE))
    msgs, state = decide(a, load_json(state_file, {}), now)
    state["checked"] = now
    log(f"{INDEXER}: " + ("down, " + a.reason if a.down else "healthy"))
    for m in msgs:
        if "--fixture" in opts:
            print(m)
        elif not send(m):
            log("alert failed to send, retry next pass")
            if a.down:
                state["alerted"] = False
    save_state(state_file, state)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
