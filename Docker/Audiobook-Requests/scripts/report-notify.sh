#!/usr/bin/env bash
# Telegram message per new audiobook problem report (README "Problem reports"). Run by abr-report-notify.path on every change of data/reports.json, as root from a root-owned copy:
# root only reads the file (data/ is the importer's, 0750); the message goes out as RUN_AS through notify.sh. First run with reports already there: they are marked as sent, nothing is sent.
set -euo pipefail
REPORTS=${REPORTS:-/home/pi/Projects/Docker/Audiobook-Requests/data/reports.json}
SEEN=${SEEN:-/var/lib/abr-report-notify/seen}
SEND=${SEND:-/home/pi/Projects/Docker/_global/scripts/notify.sh}
RUN_AS=${RUN_AS-pi}
LINK=https://books.holy-grail.ch/_hg/report/

mkdir -p "$(dirname "$SEEN")"
if [[ ! -e $REPORTS ]]; then
  [[ -e $SEEN ]] || : > "$SEEN"
  exit 0
fi
jq -e '.reports | type == "array"' "$REPORTS" >/dev/null 2>&1 || { echo "report-notify: cannot read $REPORTS" >&2; exit 1; }
ids=$(jq -r '.reports[].id' "$REPORTS")
if [[ ! -e $SEEN ]]; then
  printf '%s\n' $ids > "$SEEN.tmp" && mv "$SEEN.tmp" "$SEEN"
  exit 0
fi

send() {
  if [[ -n $RUN_AS ]]; then setpriv --reuid="$RUN_AS" --regid="$RUN_AS" --init-groups env HOME="/home/$RUN_AS" "$SEND" action "$1"; else "$SEND" action "$1"; fi
}

failed=0
for id in $ids; do
  grep -qxF -- "$id" "$SEEN" && continue
  msg=$(jq -r --arg id "$id" --arg link "$LINK" '
    def esc: gsub("&"; "&amp;") | gsub("<"; "&lt;") | gsub(">"; "&gt;");
    {"chapters": "Chapters wrong or missing", "audio": "Audio broken", "wrong-book": "Wrong book, narrator or language", "metadata": "Wrong details", "cover": "Wrong cover", "other": "Other"} as $r
    | .reports[] | select(.id == $id)
    | (if .user == "canary-test" then "🧪 " else "" end) + "📚 <b>Audiobook problem report</b>\n<b>\(.user | esc)</b>: \(.title // "?" | esc)\n\($r[.reason] // .reason | esc)"
      + ((.note // "") | (split("\n")[0] // "") | .[0:200] | if . == "" then "" else "\n" + esc end)
      + "\n\($link)"' "$REPORTS")
  if send "$msg"; then
    echo "$id" >> "$SEEN"
  else
    echo "report-notify: send failed for $id, retried on the next change" >&2
    failed=1
  fi
done
exit "$failed"
