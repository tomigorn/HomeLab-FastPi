#!/usr/bin/env bash
# Telegram alert for a failed notes build: one message per failure streak. fail = notes-build-alert.service (OnFailure), ok = notes-build.service ExecStartPost (a green build ends the streak).
set -euo pipefail

usage() {
  cat <<'EOF2'
Usage: build-alert.sh fail|ok
fail: if no streak is open, send one Telegram message (notify.sh action) naming the page and the error line of the last build, and open the streak.
ok:   close the streak, so the next failure alerts again.
State: $NOTES_ALERT_STATE (default ~/.local/state/notes-build-alert/failing). Test hooks: NOTES_ALERT_LOG (log file instead of the journal), NOTES_ALERT_NOTIFY.
Next: journalctl -u notes-build -n 40
EOF2
}

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
state=${NOTES_ALERT_STATE:-$HOME/.local/state/notes-build-alert/failing}
notify=${NOTES_ALERT_NOTIFY:-$here/../_global/scripts/notify.sh}

html() { printf '%s' "$1" | sed 's/&/\&amp;/g; s/</\&lt;/g; s/>/\&gt;/g'; }

log() {
  if [ -n "${NOTES_ALERT_LOG:-}" ]; then cat "$NOTES_ALERT_LOG"
  else journalctl -u notes-build.service -n 80 -o cat --no-pager; fi
}

case "${1:-}" in
  -h|--help) usage ;;
  ok) rm -f "$state" ;;
  fail)
    [ -e "$state" ] && exit 0
    lines=$(log)
    err=$(grep -m1 -E '^[A-Za-z0-9._/-]+\.md:[0-9]+: ' <<< "$lines" || grep -m1 -E '^(WARNING|ERROR|Error)' <<< "$lines" || tail -1 <<< "$lines")
    page=$(grep -o -m1 -E '[A-Za-z0-9._/-]+\.md' <<< "$err" || echo "unknown page")
    mkdir -p "$(dirname "$state")"
    "$notify" action "$(printf '❌ <b>Notes build failed</b>\n\n• page: %s\n• error: %s\n• log: journalctl -u notes-build' "$(html "$page")" "$(html "${err:0:200}")")"
    : > "$state"
    ;;
  *) usage >&2; exit 2 ;;
esac
