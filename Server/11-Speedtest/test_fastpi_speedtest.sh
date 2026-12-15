#!/usr/bin/env bash
# Runs fastpi-speedtest.sh against a fake speedtest binary and a fake Waker status. Usage: ./test_fastpi_speedtest.sh
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }
eq()  { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1" "expected [$2] got [$3]"; fi; }

cat > "$T/speedtest" <<'STUB'
#!/usr/bin/env bash
echo called >> "$FAKE_CALLS"
[ -n "${FAKE_FAIL:-}" ] && exit 2
printf '%s\n' "${FAKE_JSON:-{\"type\":\"result\",\"upload\":{\"bandwidth\":6026625}}}"
STUB
chmod +x "$T/speedtest"
NOW=1796500000
asleep() { echo '{"up": false, "phase": "idle", "seconds_left": null}' > "$T/status"; }
awake()  { echo '{"up": true, "phase": "idle", "seconds_left": null}' > "$T/status"; }
run() {
  : > "$T/calls"
  env -i PATH="$PATH" ST_OUT="$T/out/fastpi_upload.prom" ST_WAKER="file://$T/status" ST_BIN="$T/speedtest" ST_NOW="$NOW" FAKE_CALLS="$T/calls" "$@" \
    bash "$HERE/fastpi-speedtest.sh" > "$T/log" 2>&1; RC=$?
}
mkdir -p "$T/out"
calls() { wc -l < "$T/calls" | tr -d ' '; }

echo "fastpi-speedtest"
asleep; run
eq "never measured, beefy asleep: measures" "0|1" "$RC|$(calls)"
eq "  upload in kbit/s and the time" "fastpi_speedtest_upload_kbps 48213|fastpi_speedtest_timestamp_seconds $NOW" "$(grep -v '^#' "$T/out/fastpi_upload.prom" | paste -sd'|')"

NOW=$((1796500000 + 2 * 86400)); run
eq "measured 2 days ago: skipped, no test" "0|0" "$RC|$(calls)"

NOW=$((1796500000 + 7 * 86400)); awake; run
eq "beefy awake: skipped (someone may be watching)" "0|0" "$RC|$(calls)"
eq "  says so" "1" "$(grep -c 'beefy is awake' "$T/log")"

run ST_WAKER="file://$T/missing"
eq "Waker unreachable: skipped, tried next night" "0|0" "$RC|$(calls)"

asleep; echo '{"up": false, "phase": "waking"}' > "$T/status"; run
eq "beefy waking: skipped" "0|0" "$RC|$(calls)"

asleep; run
eq "7 days later, beefy asleep: measures again" "0|1|$NOW" "$RC|$(calls)|$(sed -n 's/^fastpi_speedtest_timestamp_seconds //p' "$T/out/fastpi_upload.prom")"

before=$(cat "$T/out/fastpi_upload.prom")
NOW=$((NOW + 7 * 86400)); run FAKE_FAIL=1
eq "speedtest fails: error, the last result stays" "1|$before" "$([ $RC -ne 0 ] && echo 1)|$(cat "$T/out/fastpi_upload.prom")"
run FAKE_JSON='{"type":"result","upload":{"bandwidth":0}}'
eq "zero upload: error, the last result stays" "1|$before" "$([ $RC -ne 0 ] && echo 1)|$(cat "$T/out/fastpi_upload.prom")"
run FAKE_JSON='not json'
eq "garbage: error, the last result stays" "1|$before" "$([ $RC -ne 0 ] && echo 1)|$(cat "$T/out/fastpi_upload.prom")"

awake; NOW=$((NOW + 1)); run ST_FORCE=1
eq "ST_FORCE=1 (by hand): measures although beefy is awake and the last run is fresh" "0|1" "$RC|$(calls)"

echo "$PASS passed, $FAIL failed"
[ "$FAIL" = 0 ]
