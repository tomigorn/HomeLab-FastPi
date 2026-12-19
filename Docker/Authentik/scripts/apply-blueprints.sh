#!/usr/bin/env bash
# After every Authentik upgrade (fixed step of the upgrade script): an upgrade re-applies stock blueprints that reset our customizations, and our unchanged files are not re-applied by themselves (same hash).
# Waits until the worker's blueprint discovery settled (every enabled stock instance applied at its file's current hash), then applies blueprints/custom/*.yaml in name order, then checks every custom instance.
#   scripts/apply-blueprints.sh [--dry-run]     --dry-run: validates each file (ak apply_blueprint --dry-run), applies nothing
# Exit 0 done and n/n instances ok, 1 a file failed or an instance is not ok, 2 discovery did not settle (nothing applied). Env: SETTLE_TRIES (60), SETTLE_SLEEP (10 s).
set -uo pipefail
AK=$(cd "$(dirname "$0")/.." && pwd)
dry=(); done_word=applied
case "${1:-}" in
  --dry-run) dry=(--dry-run); done_word=valid ;;
  "") ;;
  -h|--help) sed -n '2,5p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
  *) sed -n '2,5p' "$0" | sed 's/^# \{0,1\}//'; exit 2 ;;
esac

probe() { docker exec -i authentik-worker ak shell 2>/dev/null | grep '^@' | tail -1; }
settle_probe() { probe <<'PY'
# SETTLE_PROBE
from authentik.blueprints.models import BlueprintInstance
from authentik.blueprints.v1.tasks import blueprints_find
files = {f.path: f.hash for f in blueprints_find()}
pending = [i.path for i in BlueprintInstance.objects.filter(enabled=True).exclude(path__startswith="custom/") if i.path in files and i.last_applied_hash != files[i.path]]
print(f"@pending {len(pending)} {' '.join(pending)}" if pending else "@settled")
PY
}
status_probe() { probe <<'PY'
from authentik.blueprints.models import BlueprintInstance
from authentik.blueprints.v1.tasks import blueprints_find
files = sorted((f for f in blueprints_find() if f.path.startswith("custom/")), key=lambda f: f.path)
bad = [f.path for f in files if not BlueprintInstance.objects.filter(path=f.path, enabled=True, status="successful", last_applied_hash=f.hash).exists()]
print(f"@ok {len(files) - len(bad)}/{len(files)} {' '.join(bad)}")
PY
}

for ((i = 1; i <= ${SETTLE_TRIES:-60}; i++)); do
  s=$(settle_probe)
  [[ $s == @settled ]] && break
  echo "waiting for the worker's discovery: ${s:-no answer}"
  sleep "${SETTLE_SLEEP:-10}"
done
[[ $s == @settled ]] || { echo "NOT SETTLED after ${SETTLE_TRIES:-60} tries, nothing applied: ${s:-no answer}"; exit 2; }
echo "discovery settled"

for f in "$AK"/blueprints/custom/*.yaml; do
  rel=custom/$(basename "$f")
  if docker compose --project-directory "$AK" -f "$AK/docker-compose.yaml" exec -T server ak apply_blueprint "${dry[@]}" "$rel" >/dev/null 2>&1; then
    echo "$done_word $rel"
  else
    echo "FAIL $rel (check: scripts/blueprints-validate.sh blueprints/$rel)"; exit 1
  fi
done

st=$(status_probe)
echo "$st"
[[ $st =~ ^@ok\ ([0-9]+)/([0-9]+)\ ?$ && ${BASH_REMATCH[1]} == "${BASH_REMATCH[2]}" ]] || exit 1
echo "next: bash $AK/../_global/scripts/post-update-check.sh Authentik; bash $AK/scripts/canary-verify.sh"
