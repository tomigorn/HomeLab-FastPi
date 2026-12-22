#!/usr/bin/env bash
# Real signed-in browser check of the Tracker, run it after every Floppy update. Always at the end: the canary's Floppy account deleted, groups stripped, canary disabled.
# Needs beefy awake: curl -X POST -H X-Wake:1 http://192.168.1.2:9001/wake
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
ssh beefy-direct true || { echo "beefy is asleep, wake it first"; exit 2; }
cleanup() {
  bash "$HERE/canary-disable.sh" 2>/dev/null | grep CANARY_
  # Floppy writes tombstones for the user it is deleting and they block the commit: removed in the same transaction.
  ssh beefy-direct 'sudo docker exec -i -u abc -w /floppy floppy python manage.py shell 2>/dev/null' <<'PY' | grep FLOPPY_ || echo "FAIL: the canary's Floppy account is still there"
from django.apps import apps
from django.db import transaction
from users.models import User
with transaction.atomic():
    for u in User.objects.filter(username="canary-test"):
        uid = u.id
        u.delete()
        for name in ("DeletedMedia", "DeletedEntry"):
            apps.get_model("app", name).objects.filter(user_id=uid).delete()

print("FLOPPY_CANARY left=%s" % User.objects.filter(username="canary-test").count())
PY
}
trap cleanup EXIT
bash "$HERE/canary-enable.sh" >/dev/null
bash "$HERE/canary-groups.sh" add streaming-users | grep CANARY_
NODE_PATH=${NODE_PATH:-/home/pi/development/private/claude-config/tools/browser/node_modules} node "$HERE/tracker_browser_test.cjs" "$@"
