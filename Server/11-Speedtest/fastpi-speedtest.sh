#!/usr/bin/env bash
# fastpi's internet upload for the Activity headroom line (README.md): Ookla speedtest at most every 6 days, only while beefy sleeps (nobody can be watching), result as a small Prometheus text file.
set -uo pipefail
OUT=${ST_OUT:-/var/lib/fastpi-speedtest/fastpi_upload.prom}
WAKER=${ST_WAKER:-http://192.168.1.2:9001/status}
BIN=${ST_BIN:-/usr/local/bin/speedtest}
EVERY=${ST_EVERY_DAYS:-6}
NOW=${ST_NOW:-$(date +%s)}

# ST_FORCE=1: a run by hand (check first that nobody is watching), skips the two checks below
if [ "${ST_FORCE:-}" != 1 ]; then
  last=$(sed -n 's/^fastpi_speedtest_timestamp_seconds \([0-9]*\)$/\1/p' "$OUT" 2>/dev/null)
  if [ -n "$last" ] && [ $((NOW - last)) -lt $((EVERY * 86400)) ]; then
    echo "speedtest: last measured $(( (NOW - last) / 86400 )) days ago, next after $EVERY days"
    exit 0
  fi
  status=$(curl -sf -m 5 "$WAKER") || { echo "speedtest: Waker not reachable, skipped (tried again next night)"; exit 0; }
  if [ "$(jq -r '"\(.up)/\(.phase)"' <<<"$status" 2>/dev/null)" != "false/idle" ]; then
    echo "speedtest: beefy is awake or waking, skipped (tried again next night)"
    exit 0
  fi
fi
json=$(timeout 180 "$BIN" --accept-license --accept-gdpr --format=json 2>/dev/null) || { echo "speedtest: run failed, last result kept" >&2; exit 1; }
kbps=$(jq -r 'select(.type == "result") | .upload.bandwidth * 8 / 1000 | floor' <<<"$json" 2>/dev/null)
if ! [[ "$kbps" =~ ^[0-9]+$ ]] || [ "$kbps" -le 0 ]; then
  echo "speedtest: no upload in the answer, last result kept" >&2
  exit 1
fi
mkdir -p "$(dirname "$OUT")"
printf '# HELP fastpi_speedtest_upload_kbps Internet upload measured by the Ookla speedtest CLI.\n# TYPE fastpi_speedtest_upload_kbps gauge\nfastpi_speedtest_upload_kbps %s\nfastpi_speedtest_timestamp_seconds %s\n' "$kbps" "$NOW" > "$OUT.tmp" && mv "$OUT.tmp" "$OUT"
echo "speedtest: upload $kbps kbit/s"
