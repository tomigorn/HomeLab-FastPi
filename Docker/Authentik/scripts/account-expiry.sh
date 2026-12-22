#!/usr/bin/env bash
# Disable Authentik accounts whose end date has passed. Run by authentik-account-expiry.timer at 22:20.
set -euo pipefail
here="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")" && pwd)"
ALERT=${ALERT:-$here/../../_global/scripts/oob-alert.sh}

usage() {
  cat <<'EOF'
Usage: account-expiry.sh <command>
  status                            end dates of accounts and open invites
  run [--dry-run]                   disable accounts past their end date (Telegram message per run)
  set <username> <date|none>        end date of an account, YYYY-MM-DD, disabled that day at 22:20
  set-invite <invite> <date|none>   end date for whoever signs up with this invite
Re-enable someone: set a later date or none first, then Directory → Users → Activate.
EOF
}

ak() {
  docker exec -i -e EXPIRY_ACTION="$1" -e EXPIRY_NAME="${2:-}" -e EXPIRY_DATE="${3:-}" -e EXPIRY_DRY_RUN="${DRY_RUN:-0}" \
    authentik-server ak shell < "$here/account-expiry.py" 2>/dev/null | sed -n 's/^@//p'
}

wait_ready() {
  for _ in {1..30}; do
    [[ $(docker inspect -f '{{.State.Health.Status}}' authentik-server 2>/dev/null) == healthy ]] && return 0
    sleep 10
  done
  return 1
}

html() { sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g'; }

fail() {
  echo "$1" >&2
  if [[ ${DRY_RUN:-0} == 0 ]]; then
    "$ALERT" "⚠️ <b>Account expiry failed</b>

• $(html <<<"$1")
• Check: fastpi, <code>journalctl -u authentik-account-expiry</code>"
  fi
  exit 1
}

run() {
  wait_ready || fail "authentik-server is not healthy"
  local result disabled errors
  result=$(ak run) || fail "ak shell failed"
  [[ $result == *done ]] || fail "the check did not finish"
  disabled=$(awk -F'\t' '$1 ~ /disable/ {print $2 " (end date " $3 ")"}' <<<"$result")
  errors=$(awk -F'\t' '$1 == "error" {print $2 ": " $3}' <<<"$result")
  if [[ -z $disabled ]]; then
    echo "nobody to disable"
  elif [[ ${DRY_RUN:-0} == 1 ]]; then
    echo "would disable: $disabled"
  else
    echo "disabled: $disabled"
    "$ALERT" "⏳ <b>Account disabled</b>

$(html <<<"$disabled" | sed 's/^/• /')"
  fi
  [[ -z $errors ]] || fail "$errors"
}

show() {
  local result
  result=$(ak "$@") || { echo "ak shell failed; is authentik-server running?" >&2; exit 1; }
  [[ $result == *done ]] || { echo "the command did not finish; is authentik-server running?" >&2; exit 1; }
  if [[ $result == error* ]]; then
    awk -F'\t' '$1 == "error" {print $2 ": " $3}' <<<"$result" >&2
    echo "Next: account-expiry.sh status" >&2
    exit 1
  fi
  result=$(sed '$d' <<<"$result")
  if [[ -n $result ]]; then column -t -s $'\t' <<<"$result"; else echo "no end dates set"; fi
}

case "${1:-}" in
  status) show status ;;
  run)
    case "${2:-}" in --dry-run) DRY_RUN=1 ;; "") ;; *) usage >&2; exit 2 ;; esac
    run ;;
  set | set-invite)
    [[ $# == 3 ]] || { usage >&2; exit 2; }
    show "$@"
    echo "Next: account-expiry.sh status" ;;
  -h | --help) usage ;;
  *) usage >&2; exit 2 ;;
esac
