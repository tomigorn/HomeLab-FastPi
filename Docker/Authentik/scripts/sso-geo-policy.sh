#!/usr/bin/env bash
# Impossible-travel check and new-country alert on the login (scripts/sso-geo-policy.py, README "Impossible travel").
#   sso-geo-policy.sh status | apply | rollback
# apply: DB dump first, then applied, then a real login + MFA with the canary; rolls back on failure. rollback: deletes only the objects apply created.
set -uo pipefail
cd /home/pi/Projects/Docker/Authentik || exit 1
OOB=/home/pi/Projects/Docker/_global/scripts/oob-alert.sh

run() { sudo docker compose exec -T -e MODE="$1" server ak shell < scripts/sso-geo-policy.py 2>/dev/null | grep -E '^(STATUS|APPLIED|ROLLED_BACK|ORDER_TAKEN)( |$)'; }
reach() { docker exec authentik-worker python3 -c "import urllib.request; print('STATUS alertmanager', urllib.request.urlopen('http://alertmanager:9093/-/ready', timeout=5).status)" 2>/dev/null || echo "STATUS alertmanager unreachable (network alertmanager-ingest)"; }

case "${1:-}" in
  status) run status; reach ;;
  apply)
    mkdir -p backups && chmod 700 backups
    dump="backups/authentik-db-$(date +%F-%H%M)-pre-sso-geo.dump"
    # shellcheck disable=SC2024 # the dump belongs to the calling user on purpose, only docker needs sudo
    sudo docker compose exec -T postgresql sh -c 'pg_dump -U "$POSTGRES_USER" -Fc "$POSTGRES_DB"' > "$dump"
    chmod 600 "$dump"
    [ "$(stat -c %s "$dump")" -gt 1000000 ] || { echo "DB_DUMP_FAILED $dump"; exit 1; }
    echo "DB dump $dump ($(du -h "$dump" | cut -f1) on disk)"
    run apply
    if bash scripts/canary-verify.sh; then
      echo "SSO_GEO_APPLIED_AND_VERIFIED"
      reach
    else
      echo "VERIFY FAILED - rolling back"
      run rollback
      bash "$OOB" $'🟠 <b>Authentik impossible-travel apply failed</b>\n\n• Login check failed\n• Rolled back automatically' || true
      exit 1
    fi
    ;;
  rollback) run rollback ;;
  *) echo "usage: $0 status|apply|rollback"; exit 2 ;;
esac
