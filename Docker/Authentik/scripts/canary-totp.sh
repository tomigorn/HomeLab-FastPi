#!/usr/bin/env bash
# Canary's authenticator for an enrolment test. Usage: canary-totp.sh remove | restore | list
# remove: deletes all of the canary's TOTP devices.  restore: back to exactly the one "canary-totp" device from secrets/canary.env (what canary-verify.sh needs).
set -euo pipefail
cd /home/pi/Projects/Docker/Authentik
case "${1:-}" in remove|restore|list) ;; *) echo "usage: $0 remove|restore|list" >&2; exit 2;; esac
HEX=$(python3 -c "import base64,sys; print(base64.b32decode(dict(l.strip().split('=',1) for l in open(sys.argv[1]) if '=' in l)['CANARY_TOTP_B32']).hex())" secrets/canary.env)
sudo docker compose exec -T -e ACTION="$1" -e KEY="$HEX" server ak shell <<'PY' 2>/dev/null | grep '^CANARY_TOTP'
import os
from authentik.core.models import User
from authentik.stages.authenticator_totp.models import TOTPDevice
u = User.objects.get(username="canary-test")
act = os.environ["ACTION"]
if act in ("remove", "restore"):
    TOTPDevice.objects.filter(user=u).delete()
if act == "restore":
    TOTPDevice.objects.create(user=u, name="canary-totp", confirmed=True, digits=6, key=os.environ["KEY"])
print("CANARY_TOTP devices=%s" % [d.name for d in TOTPDevice.objects.filter(user=u)])
PY
