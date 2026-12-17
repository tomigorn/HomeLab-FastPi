#!/usr/bin/env bash
# Catch-up of audiobooks never matched (importer --catch-up): report file + a note in the 19:00 Telegram digest.
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: metadata-catchup.sh [--apply] [report.md]
  (no flag)  dry run: decides certain / uncertain, changes nothing in Audiobookshelf
  --apply    matches the certain books (ABS match by ASIN, empty fields filled, nothing overwritten)
  report.md  default ~/audiobook-catchup-<date>.md
Next: read the report's "Uncertain" list; for a dry run that looks right, run again with --apply.
EOF
}

apply=""
out="$HOME/audiobook-catchup-$(date +%F).md"
for a in "$@"; do
  case "$a" in
    -h|--help) usage; exit 0 ;;
    --apply) apply="--apply" ;;
    -*) usage >&2; exit 2 ;;
    *) out="$a" ;;
  esac
done

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT
docker exec audiobook-importer /audiobook-importer --catch-up $apply > "$tmp"
mv "$tmp" "$out"
trap - EXIT
counts=$(sed -n 3p "$out")
echo "$counts"
echo "report: $out"
"$here/../../_global/scripts/notify.sh" digest audiobook-catchup "Audiobook catch-up (${apply:+applied}${apply:-dry run}): $counts. Uncertain ones listed in $out"
