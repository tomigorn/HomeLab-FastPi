#!/usr/bin/env bash
# Validates blueprint files inside Authentik with the importer's validate() (the same as POST /api/v3/managed/blueprints/validate/): runs in a rolled-back transaction, writes nothing. Works on drafts outside blueprints/custom.
#   scripts/blueprints-validate.sh [--container authentik-server] <file.yaml>...
# Prints "valid <file>" or "invalid <file>" plus the warning/error log lines. Exit 0 all valid, 1 one invalid, 2 usage.
set -uo pipefail
container=authentik-server
[[ ${1:-} == --container ]] && { container=$2; shift 2; }
[[ ${1:-} == -h || ${1:-} == --help ]] && { sed -n '2,4p' "$0" | sed 's/^# \{0,1\}//'; exit 0; }
[[ $# -gt 0 ]] || { sed -n '2,4p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
rc=0
for f in "$@"; do
  [[ -r $f ]] || { echo "invalid $f: not readable"; rc=1; continue; }
  out=$(python3 - "$f" <<'PY' | docker exec -i "$container" ak shell 2>/dev/null | sed -n 's/^@//p'
import json, sys
print("CONTENT = " + json.dumps(open(sys.argv[1], encoding="utf-8").read()))
print('''
from authentik.blueprints.v1.importer import Importer
try:
    imp = Importer.from_string(CONTENT)
    ok, logs = imp.validate()
except Exception as exc:
    ok, logs = False, []
    print(f"@log {type(exc).__name__}: {exc}")
for l in logs:
    if l.log_level in ("warning", "error", "critical"):
        print(f"@log {l.event} {l.attributes}"[:400])
print("@" + ("valid" if ok else "invalid"))
''')
PY
)
  result=$(tail -1 <<<"$out")
  if [[ $result == valid ]]; then echo "valid $f"
  else echo "invalid $f"; grep '^log ' <<<"$out" | sed 's/^log /  /'; [[ -n $out ]] || echo "  no answer from $container"; rc=1; fi
done
[[ $rc == 0 ]] && echo "next: copy the file into blueprints/custom (the worker applies it within seconds), then scripts/apply-blueprints.sh --dry-run" || echo "next: fix the file, run this again; nothing was written"
exit $rc
