#!/usr/bin/env bash
# Real signed-in check of the audiobook problem reports (README "Problem reports"). Always at the end: the canary's reports removed, groups stripped, canary disabled.
# The canary keeps its Audiobookshelf account (EN library only). Each test report sends one Telegram message. Screenshots: OUT (default ~/.cache/claude-work/report-browser-test).
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
AK=/home/pi/Projects/Docker/Authentik/scripts
export OUT=${OUT:-$HOME/.cache/claude-work/report-browser-test}
mkdir -p "$OUT"
export NODE_PATH=${NODE_PATH:-/home/pi/development/private/claude-config/tools/browser/node_modules}
cleanup() {
  sudo python3 -I - "$HERE/../data/reports.json" <<'PY'
import json, os, sys
p = sys.argv[1]
if not os.path.exists(p):
    print("REPORTS_CANARY none"); sys.exit()
d = json.load(open(p))
before = len(d["reports"])
d["reports"] = [r for r in d["reports"] if r.get("user") != "canary-test"]
d.get("filed", {}).pop("canary-test", None)
st = os.stat(p)
with open(p + ".tmp", "w") as f:
    json.dump(d, f, indent=2)
os.chown(p + ".tmp", st.st_uid, st.st_gid)
os.chmod(p + ".tmp", st.st_mode & 0o777)
os.replace(p + ".tmp", p)
print("REPORTS_CANARY removed=%d left=%d" % (before - len(d["reports"]), len(d["reports"])))
PY
  bash "$AK/canary-groups.sh" remove streaming-admins streaming-requesters streaming-users | grep CANARY_
  bash "$AK/canary-disable.sh" 2>/dev/null | grep CANARY_
}
trap cleanup EXIT
fail=0
bash "$AK/canary-enable.sh" >/dev/null
bash "$AK/canary-groups.sh" add streaming-users streaming-requesters | grep CANARY_
node "$HERE/report_browser_test.cjs" abs-login || fail=1
sudo python3 -I "$HERE/abs-canary.py" limit-en || fail=1
DE_ITEM=$(sudo python3 -I "$HERE/abs-canary.py" de-item) node "$HERE/report_browser_test.cjs" report || fail=1
bash "$AK/canary-groups.sh" add streaming-admins | grep CANARY_
node "$HERE/report_browser_test.cjs" admin || fail=1
bash "$AK/canary-groups.sh" remove streaming-admins | grep CANARY_
node "$HERE/report_browser_test.cjs" reporter || fail=1
sudo cat /var/lib/abr-report-notify/seen 2>/dev/null | grep -c . | sed 's/^/TELEGRAM_SENT_IDS /'
exit $fail
