#!/usr/bin/env bash
# Runs fastpi-auto-reboot.sh and fastpi-boot-check.sh against stubs (systemctl, pgrep, fuser, df, findmnt, notify, reboot); never reboots. Usage: ./test_fastpi_auto_reboot.sh
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }
eq()  { if [ "$2" = "$3" ]; then ok "$1"; else bad "$1" "expected [$2] got [$3]"; fi; }
has() { if grep -q -- "$2" "${3:-$T/log}"; then ok "$1"; else bad "$1" "no [$2] in: $(tr '\n' ' ' < "${3:-$T/log}")"; fi; }

B="$T/bin"; mkdir -p "$B"
cat > "$B/systemctl" <<'STUB'
#!/usr/bin/env bash
case "$1" in
  reboot) echo "systemctl reboot" >> "$FAKE_CALLS"; exit 0 ;;
  is-active) shift; [ "$1" = --quiet ] && shift
    for u in "$@"; do for a in ${FAKE_ACTIVE:-}; do [ "$u" = "$a" ] && exit 0; done; done; exit 3 ;;
esac
exit 1
STUB
cat > "$B/pgrep" <<'STUB'
#!/usr/bin/env bash
[ -n "${FAKE_PGREP:-}" ] && [[ "$*" == *"$FAKE_PGREP"* ]] && { echo 4242; exit 0; }
exit 1
STUB
cat > "$B/fuser" <<'STUB'
#!/usr/bin/env bash
[ "${FAKE_DPKG:-}" = 1 ] && exit 0; exit 1
STUB
cat > "$B/df" <<'STUB'
#!/usr/bin/env bash
printf 'Use%%\n %s%%\n' "${FAKE_PCENT:-40}"
STUB
cat > "$B/findmnt" <<'STUB'
#!/usr/bin/env bash
echo "${FAKE_ROOTOPTS:-rw,noatime}"
STUB
cat > "$B/notify" <<'STUB'
#!/usr/bin/env bash
echo "notify $*" | tr '\n' ' ' >> "$FAKE_CALLS"; echo >> "$FAKE_CALLS"
STUB
cat > "$B/reboot-cmd" <<'STUB'
#!/usr/bin/env bash
echo "REBOOT" >> "$FAKE_CALLS"
STUB
chmod +x "$B"/*

NOW=1797500000
setup() {
  rm -rf "$T/s"; mkdir -p "$T/s/state" "$T/s/claude/-home-pi" "$T/s/prom" "$T/s/locks"
  : > "$T/s/reboot-required"; printf 'linux-image-6.18.65+rpt-rpi-2712\ndbus\n' > "$T/s/reboot-required.pkgs"
  touch -d "@$((NOW - 9 * 86400))" "$T/s/reboot-required"
  printf '# Now\n\nNo batch running. Last report: x\n' > "$T/s/now.md"
  touch -d "@$((NOW - 3 * 3600))" "$T/s/claude/-home-pi/old.jsonl"
}
run() {
  : > "$T/calls"
  env -i PATH="$B:$PATH" FAKE_CALLS="$T/calls" AR_NOW="$NOW" AR_UPTIME="${UP:-900000}" \
    AR_REQUIRED="$T/s/reboot-required" AR_NOW_MD="$T/s/now.md" AR_CLAUDE_DIR="$T/s/claude" \
    AR_STATE="$T/s/state" AR_PROM="$T/s/prom/fastpi_auto_reboot.prom" AR_BEEFY_LOCKS="$T/s/locks" \
    AR_REBOOT_CMD="$B/reboot-cmd" AR_NOTIFY="$B/notify" "$@" \
    bash "$HERE/fastpi-auto-reboot.sh" ${ARGS:-} > "$T/log" 2>&1; RC=$?
}
reboots() { grep -c REBOOT "$T/calls" 2>/dev/null | tr -d ' '; }
prom() { grep -v '^#' "$T/s/prom/fastpi_auto_reboot.prom" 2>/dev/null; }

echo "fastpi-auto-reboot"
setup; run
eq "all ok: reboots once, exit 0" "0|1" "$RC|$(reboots)"
has "  Telegram names the packages" "notify action .*linux-image-6.18.65+rpt-rpi-2712, dbus" "$T/calls"
eq "  Telegram before the reboot" "notify|REBOOT" "$(cut -c1-6 "$T/calls" | tr -d ' ' | paste -sd'|')"
eq "  state file records the reboot time" "$NOW" "$(cat "$T/s/state/last-reboot" 2>/dev/null)"
eq "  metric: result rebooted" '1' "$(prom | sed -n 's/^fastpi_auto_reboot_last_result{result="rebooted",reason=""} //p')"

skip_case() { # skip_case <name> <log text> [env...]
  local name=$1 text=$2; shift 2
  run "$@"
  if [ "$RC|$(reboots)" = "0|0" ]; then ok "$name: skipped, exit 0"; else bad "$name: skipped, exit 0" "rc=$RC reboots=$(reboots)"; fi
  has "  says why" "$text"
}
setup; rm "$T/s/reboot-required"
skip_case "no reboot required" "skip: no reboot required"
eq "  no Telegram" "0" "$(grep -c notify "$T/calls")"
eq "  metric: pending since 0" "0" "$(prom | sed -n 's/^fastpi_auto_reboot_pending_since_timestamp_seconds //p')"

setup; printf '# Now\n\n**Batch 2026-12-14 running since 00:55 CET (owner away)** · goal\n' > "$T/s/now.md"
skip_case "batch running in now.md" "skip:.*batch running"
eq "  metric: reason batch" '1' "$(prom | sed -n 's/^fastpi_auto_reboot_last_result{result="skipped",reason="batch"} //p')"
eq "  metric: pending since the flag file" "$((NOW - 9 * 86400))" "$(prom | sed -n 's/^fastpi_auto_reboot_pending_since_timestamp_seconds //p')"

setup; mkdir -p "$T/s/claude/-home-pi-batch/x/subagents"; touch -d "@$((NOW - 10 * 60))" "$T/s/claude/-home-pi-batch/x/subagents/a.jsonl"
skip_case "Claude transcript written 10 min ago (also in a subfolder)" "skip:.*claude session active"
setup; touch -d "@$((NOW - 45 * 60))" "$T/s/claude/-home-pi/idle.jsonl"; run
eq "Claude session idle 45 min: reboots (idle sessions do not block)" "0|1" "$RC|$(reboots)"

setup; skip_case "backup running" "skip:.*fastpi-backup.service active" FAKE_ACTIVE="fastpi-backup.service"
setup; skip_case "apt-daily-upgrade running" "skip:.*apt-daily-upgrade.service active" FAKE_ACTIVE="apt-daily-upgrade.service"
setup; skip_case "auto-update running" "skip:.*auto-update.service active" FAKE_ACTIVE="auto-update.service"
setup; skip_case "restic process" "skip:.*restic running" FAKE_PGREP="restic"
setup; touch -d "@$((NOW - 120))" "$T/s/locks/abc"
skip_case "fresh lock in beefy's repo (beefy backing up)" "skip:.*beefy backup writing"
setup; touch -d "@$((NOW - 3 * 3600))" "$T/s/locks/stale"; run
eq "stale lock (3 h) in beefy's repo: reboots" "0|1" "$RC|$(reboots)"
setup; skip_case "dpkg lock held" "skip:.*apt/dpkg lock held" FAKE_DPKG=1
setup; skip_case "docker build running" "skip:.*docker build running" FAKE_PGREP="build"
setup; UP=1800 skip_case "uptime 30 min" "skip:.*uptime"
setup; echo $((NOW - 20 * 3600)) > "$T/s/state/last-reboot"
skip_case "auto reboot 20 h ago" "skip:.*last auto reboot"
setup; echo $((NOW - 25 * 3600)) > "$T/s/state/last-reboot"; run
eq "auto reboot 25 h ago: reboots" "0|1" "$RC|$(reboots)"
setup; skip_case "root filesystem 97 %" "skip:.*root filesystem 97" FAKE_PCENT=97
setup; skip_case "root read-only" "skip:.*read-only" FAKE_ROOTOPTS="ro,noatime"

setup; printf '**Batch 2026-12-14 running since 00:55**\n' > "$T/s/now.md"; touch -d "@$NOW" "$T/s/claude/-home-pi/live.jsonl"
skip_case "batch and session: lists both reasons" "skip: batch running; claude session active"

setup; ARGS=--dry-run run
eq "--dry-run, all ok: no reboot, no Telegram" "0|0|0" "$RC|$(reboots)|$(grep -c notify "$T/calls")"
has "  prints the decision" "dry run: would reboot"
eq "  no state written" "" "$(cat "$T/s/state/last-reboot" 2>/dev/null)"

setup; run AR_REBOOT_CMD=
eq "not root and no reboot command given: refuses, no reboot" "1|0" "$([ "$RC" -ne 0 ] && echo 1)|$(reboots)"

echo "fastpi-boot-check"
cat > "$B/check" <<'STUB'
#!/usr/bin/env bash
echo "check $*" >> "$FAKE_CALLS"
for f in ${FAKE_FAILS:-}; do [ "$f" = "$1" ] && { echo "FAILED: x"; exit 1; }; done
echo "fine"
STUB
chmod +x "$B/check"
bc() {
  : > "$T/calls"
  env -i PATH="$B:$PATH" FAKE_CALLS="$T/calls" BC_AR_STATE="$T/s/state" BC_STATE="$T/s/bc" BC_PROM="$T/s/prom/fastpi_boot_check.prom" \
    BC_SETTLE_MIN=0 BC_SETTLE_MAX=0 BC_NOTIFY="$B/notify" BC_CHECK="$B/check" BC_NOW="$NOW" "$@" \
    bash "$HERE/fastpi-boot-check.sh" > "$T/log" 2>&1; RC=$?
}
setup; rm -rf "$T/s/bc"; bc
eq "no auto reboot recorded: nothing checked, no Telegram" "0|0" "$RC|$(wc -l < "$T/calls" | tr -d ' ')"
echo $((NOW - 600)) > "$T/s/state/last-reboot"; bc
eq "after an auto reboot: all checks run" "post-update|post-update|post-update|post-update|post-update|canary|dns|public" "$(grep '^check' "$T/calls" | cut -d' ' -f2 | paste -sd'|')"
has "  Telegram OK" "notify action .*boot check OK" "$T/calls"
eq "  metric ok 1" "1" "$(sed -n 's/^fastpi_boot_check_ok //p' "$T/s/prom/fastpi_boot_check.prom")"
bc
eq "same reboot again (next boot): not checked twice" "0" "$(wc -l < "$T/calls" | tr -d ' ')"
echo $((NOW - 300)) > "$T/s/state/last-reboot"; bc FAKE_FAILS="canary dns"
has "failed checks: Telegram names them" "notify action .*boot check FAILED.*canary.*dns" "$T/calls"
eq "  metric ok 0, exit 1" "0|1" "$(sed -n 's/^fastpi_boot_check_ok //p' "$T/s/prom/fastpi_boot_check.prom")|$RC"

echo "$PASS passed, $FAIL failed"
[ "$FAIL" = 0 ]
