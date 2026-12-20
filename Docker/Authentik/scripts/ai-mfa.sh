#!/usr/bin/env bash
# Own login + second-factor check for the AI chat (scripts/ai-mfa.py, spec docs/specs/ai-mfa-sessions.md).
#   ai-mfa.sh status | apply | rollback
# apply: DB dump + provider values saved first, then applied, then a real login + MFA with the canary (other apps' login); rolls back on failure.
set -uo pipefail
cd /home/pi/Projects/Docker/Authentik || exit 1
STATE=backups/ai-mfa-before.json
OOB=/home/pi/Projects/Docker/_global/scripts/oob-alert.sh

run() { sudo docker compose exec -T -e MODE="$1" -e BACKUP="${2:-}" server ak shell < scripts/ai-mfa.py 2>/dev/null | grep -E '^(STATUS|APPLIED|ROLLED_BACK|BACKUP) '; }

case "${1:-}" in
  status) run status ;;
  apply)
    mkdir -p backups && chmod 700 backups
    if [ ! -e "$STATE" ]; then
      dump="backups/authentik-db-$(date +%F-%H%M)-pre-ai-mfa.dump"
      # shellcheck disable=SC2024 # the dump belongs to the calling user on purpose, only docker needs sudo
      sudo docker compose exec -T postgresql sh -c 'pg_dump -U "$POSTGRES_USER" -Fc "$POSTGRES_DB"' > "$dump"
      chmod 600 "$dump"
      [ "$(stat -c %s "$dump")" -gt 1000000 ] || { echo "DB_DUMP_FAILED $dump"; exit 1; }
      echo "DB dump $dump ($(du -h "$dump" | cut -f1) on disk)"
      run backup | sed -n 's/^BACKUP //p' > "$STATE"
      chmod 600 "$STATE"
      python3 -c "import json,sys; json.load(open(sys.argv[1]))" "$STATE" || { echo "STATE_SAVE_FAILED"; rm -f "$STATE"; exit 1; }
    fi
    run apply
    if bash scripts/canary-verify.sh; then
      echo "AI_MFA_APPLIED_AND_VERIFIED"
      run status
    else
      echo "VERIFY FAILED - rolling back"
      "$0" rollback
      bash "$OOB" $'🟠 <b>Authentik AI MFA apply failed</b>\n\n• Login check failed\n• Rolled back automatically' || true
      exit 1
    fi
    ;;
  rollback)
    [ -e "$STATE" ] || { echo "no saved state ($STATE)"; exit 1; }
    run rollback "$(cat "$STATE")" && mv "$STATE" "$STATE.rolled-back"
    ;;
  *) echo "usage: $0 status|apply|rollback"; exit 2 ;;
esac
