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
  is-active) [ -n "${FAKE_SYSTEMCTL_FAIL:-}" ] && { echo "Failed to connect to bus" >&2; exit 1; }
    shift; for a in ${FAKE_ACTIVE:-}; do [ "$1" = "$a" ] && { echo active; exit 0; }; done; echo inactive; exit 3 ;;
esac
exit 1
STUB
cat > "$B/pgrep" <<'STUB'
#!/usr/bin/env bash
[ -n "${FAKE_PGREP_RC:-}" ] && exit "$FAKE_PGREP_RC"
[ -n "${FAKE_PGREP:-}" ] && [[ "$*" == *"$FAKE_PGREP"* ]] && { echo 4242; exit 0; }
exit 1
STUB
cat > "$B/fuser" <<'STUB'
#!/usr/bin/env bash
[ "${FAKE_DPKG:-}" = err ] && { echo "fuser: cannot access" >&2; exit 1; }
[ "${FAKE_DPKG:-}" = 1 ] && exit 0; exit 1
STUB
cat > "$B/df" <<'STUB'
#!/usr/bin/env bash
printf 'Use%%\n %s%%\n' "${FAKE_PCENT:-40}"
STUB
cat > "$B/findmnt" <<'STUB'
#!/usr/bin/env bash
[ "${FAKE_ROOTOPTS:-}" = err ] && exit 1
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
  env -i PATH="$B:$PATH" FAKE_CALLS="$T/calls" AR_NOW="$NOW" AR_UPTIME="${UP-900000}" \
    AR_REQUIRED="$T/s/reboot-required" AR_NOW_MD="$T/s/now.md" AR_CLAUDE_DIR="$T/s/claude" \
    AR_STATE="$T/s/state" AR_PROM="$T/s/prom/fastpi_auto_reboot.prom" AR_BEEFY_LOCKS="$T/s/locks" \
    AR_REBOOT_CMD="$B/reboot-cmd" AR_NOTIFY="$B/notify" AR_ROOT=1 AR_BOOT_ID=boot-a "$@" \
    bash "$HERE/fastpi-auto-reboot.sh" ${ARGS:-} > "$T/log" 2>&1; RC=$?
}
reboots() { grep -c REBOOT "$T/calls" 2>/dev/null | tr -d ' '; }
prom() { grep -v '^#' "$T/s/prom/fastpi_auto_reboot.prom" 2>/dev/null; }

echo "fastpi-auto-reboot"
setup; run
eq "all ok: reboots once, exit 0" "0|1" "$RC|$(reboots)"
has "  Telegram names the packages" "notify action .*linux-image-6.18.65+rpt-rpi-2712, dbus" "$T/calls"
eq "  Telegram before the reboot" "notify|REBOOT" "$(cut -c1-6 "$T/calls" | tr -d ' ' | paste -sd'|')"
eq "  state file records the reboot time and the boot id" "$NOW boot-a" "$(cat "$T/s/state/last-reboot" 2>/dev/null)"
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
setup; skip_case "vl-feeder pass running" "skip:.*vl-feeder-pass.service active" FAKE_ACTIVE="vl-feeder-pass.service"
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

cannot() { # cannot <name> <what> [env...]: a check that cannot be evaluated skips (fail closed)
  local name=$1 what=$2; shift 2
  skip_case "$name" "skip:.*cannot check $what" "$@"
}
setup; rm "$T/s/now.md"; cannot "now.md missing" "now.md"
setup; chmod 000 "$T/s/now.md"; [ "$(id -u)" = 0 ] || cannot "now.md unreadable" "now.md"
for l in '**Batch 2026-12-18: running** x' '**Batch running (2026-12-18)**' '**Batch 2026-12-18** running since 01:00' '**BATCH 2026-12-18 RUNNING**'; do
  setup; printf '# Now\n\n%s\n' "$l" > "$T/s/now.md"; skip_case "batch line [$l]" "skip:.*batch running"
done
setup; printf '# Now\n\nNo batch running. Batch 2026-12-17 finished.\n' > "$T/s/now.md"; run
eq "finished batch / No batch running: reboots" "0|1" "$RC|$(reboots)"
for l in 'What the running batch is doing. Reloads every 30 s. States: 📋 queued · 🔨 working · 🔍 verifying · ✅ done · ❌ blocked.' '**No batch running.** Last batch 2026-12-17 22:50 → 12-18 02:20' '## Batch 2026-12-18 running since 01:00' 'Previous batch was running until 15:47'; do
  setup; printf '# Now\n\n%s\n' "$l" > "$T/s/now.md"; run
  eq "not a bold batch status line [${l:0:40}]: reboots" "0|1" "$RC|$(reboots)"
done
setup; rm -rf "$T/s/claude"; cannot "transcripts folder missing" "claude transcripts"
setup; rm -rf "$T/s/locks"; cannot "beefy repo locks folder missing" "beefy backup lock"
setup; UP=x cannot "uptime not a number" "uptime"
setup; UP='' cannot "uptime empty" "uptime"
setup; cannot "systemctl fails" "fastpi-backup.service" FAKE_SYSTEMCTL_FAIL=1
setup; cannot "pgrep fails" "restic" FAKE_PGREP_RC=3
setup; cannot "fuser error" "apt/dpkg lock" FAKE_DPKG=err
setup; cannot "not root: apt/dpkg lock cannot be seen" "apt/dpkg lock" AR_ROOT=0
setup; cannot "findmnt fails" "root filesystem mode" FAKE_ROOTOPTS=err
setup; cannot "df garbage" "root filesystem use" FAKE_PCENT=x
setup; echo garbage > "$T/s/state/last-reboot"; cannot "state file garbage" "last auto reboot"
setup; echo $((NOW - 25 * 3600)) > "$T/s/state/last-reboot"; chmod 000 "$T/s/state/last-reboot"; [ "$(id -u)" = 0 ] || cannot "state file unreadable" "last auto reboot"
setup; chmod 555 "$T/s/state"; [ "$(id -u)" = 0 ] || { run
  eq "state file cannot be written: no reboot, exit 1" "1|0" "$([ "$RC" -ne 0 ] && echo 1)|$(reboots)"
  has "  Telegram: state write failed" "notify action .*state write failed" "$T/calls"; }
chmod 755 "$T/s/state"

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
cat > "$B/docker" <<'STUB'
#!/usr/bin/env bash
[ -n "${FAKE_DOCKER_FAIL:-}" ] && { echo "Cannot connect to the Docker daemon" >&2; exit 1; }
case "$1" in
  ps) if [ "${2:-}" = -q ]; then if [ -s "$FAKE_INSPECT" ]; then echo id1 id2; fi; else cat "$FAKE_RUNNING"; fi ;;
  inspect) cat "$FAKE_INSPECT" ;;
  start) echo "docker start $2" >> "$FAKE_CALLS"
    for n in ${FAKE_NOSTART:-}; do [ "$n" = "$2" ] && { echo "Error: No such container: $2" >&2; exit 1; }; done
    echo "$2" >> "$FAKE_RUNNING"; echo "$2" ;;
  *) exit 1 ;;
esac
STUB
cat > "$B/sleep" <<'STUB'
#!/usr/bin/env bash
echo "$1" >> "$FAKE_SLEEPS"
STUB
chmod +x "$B/docker" "$B/sleep"
printf 'crowdsec\nprometheus\ntraefik\n' > "$T/snap"; cp "$T/snap" "$T/running"
bc() {
  : > "$T/calls"
  env -i PATH="$B:$PATH" FAKE_CALLS="$T/calls" BC_AR_STATE="$T/s/state" BC_STATE="$T/s/bc" BC_PROM="$T/s/prom/fastpi_boot_check.prom" \
    BC_SETTLE_MIN=0 BC_SETTLE_MAX=0 BC_NOTIFY="$B/notify" BC_CHECK="$B/check" BC_NOW="$NOW" BC_BOOT_ID=boot-b BC_BOOT_TIME=$((NOW - 400)) \
    BC_DOCKER="$B/docker" BC_SNAPSHOT="$T/snap" BC_RESTORE_AFTER=0 BC_RECHECK=0 FAKE_RUNNING="$T/running" FAKE_SLEEPS="$T/sleeps" "$@" \
    bash "$HERE/fastpi-boot-check.sh" > "$T/log" 2>&1; RC=$?
}
setup; rm -rf "$T/s/bc"; bc
eq "no auto reboot recorded: nothing checked, no Telegram" "0|0" "$RC|$(wc -l < "$T/calls" | tr -d ' ')"
echo "$((NOW - 600)) boot-b" > "$T/s/state/last-reboot"; bc
eq "marker from this same boot (reboot never happened): nothing checked" "0|0" "$RC|$(wc -l < "$T/calls" | tr -d ' ')"
echo "$((NOW - 400 - 3600)) boot-a" > "$T/s/state/last-reboot"; bc
eq "marker 1 h before this boot (ordinary later boot): nothing checked" "0|0" "$RC|$(wc -l < "$T/calls" | tr -d ' ')"
echo "garbage" > "$T/s/state/last-reboot"; bc
eq "garbage marker: nothing checked" "0|0" "$RC|$(wc -l < "$T/calls" | tr -d ' ')"
echo "$((NOW - 600)) boot-a" > "$T/s/state/last-reboot"; bc
eq "after an auto reboot: all checks run" "post-update|post-update|post-update|post-update|post-update|canary|dns|public" "$(grep '^check' "$T/calls" | cut -d' ' -f2 | paste -sd'|')"
has "  Telegram OK" "notify action .*boot check OK" "$T/calls"
eq "  metric ok 1" "1" "$(sed -n 's/^fastpi_boot_check_ok //p' "$T/s/prom/fastpi_boot_check.prom")"
bc
eq "same reboot again (next boot): not checked twice" "0" "$(wc -l < "$T/calls" | tr -d ' ')"
echo "$((NOW - 500)) boot-a" > "$T/s/state/last-reboot"; bc FAKE_FAILS="canary dns"
has "failed checks: Telegram names them" "notify action .*boot check FAILED.*canary.*dns" "$T/calls"
eq "  metric ok 0, exit 1" "0|1" "$(sed -n 's/^fastpi_boot_check_ok //p' "$T/s/prom/fastpi_boot_check.prom")|$RC"

echo "boot check, every boot: containers from the shutdown snapshot that Docker did not start"
setup; rm -rf "$T/s/bc"; printf 'traefik\n' > "$T/running"; bc
eq "two missing (no auto reboot): both started, Telegram, exit 0" "docker start crowdsec|docker start prometheus|0" "$(grep '^docker' "$T/calls" | paste -sd'|')|$RC"
has "  Telegram names the started ones" "notify action .*started by the boot check.*crowdsec, prometheus" "$T/calls"
eq "  Telegram HTML: only <b> and <blockquote> tags (a stray <name> makes the API answer 400)" "" "$(grep -oE '<[^>]*>' "$T/calls" | grep -vE '^</?(b|blockquote( expandable)?)>$')"
eq "  no edge checks without an auto reboot" "0" "$(grep -c '^check' "$T/calls")"
printf 'traefik\n' > "$T/running"; bc FAKE_NOSTART=prometheus
has "one cannot be started: Telegram names it as still down" "notify action .*still down: prometheus" "$T/calls"
has "  and the started one" "notify action .*started by the boot check: crowdsec" "$T/calls"
eq "  exit 1" "1" "$RC"
cp "$T/snap" "$T/running"; printf 'traefik\nprometheus\n' > "$T/running"
echo "$((NOW - 600)) boot-a" > "$T/s/state/last-reboot"; bc
eq "after an auto reboot: start first, then the edge checks" "docker|check" "$(grep -E "^(docker|check)" "$T/calls" | cut -d" " -f1 | uniq | paste -sd"|")"
setup; rm -rf "$T/s/bc"; cp "$T/snap" "$T/running"; mv "$T/snap" "$T/snap.bak"; bc
has "snapshot missing: Telegram says it cannot check" "notify action .*no container snapshot" "$T/calls"
eq "  exit 1, nothing started" "1|0" "$RC|$(grep -c '^docker' "$T/calls")"
mv "$T/snap.bak" "$T/snap"
: > "$T/sleeps"; bc BC_RESTORE_AFTER=600
eq "restore waits until 10 min after boot (booted 400 s ago)" "200" "$(head -1 "$T/sleeps")"
: > "$T/sleeps"; bc BC_RESTORE_AFTER=600 BC_BOOT_TIME=$((NOW - 900))
eq "  booted 15 min ago: no wait" "" "$(grep -v '^0$' "$T/sleeps")"

echo "fastpi-container-snapshot"
snap() {
  : > "$T/calls"
  env -i PATH="$B:$PATH" FAKE_CALLS="$T/calls" FAKE_INSPECT="$T/inspect" SNAP_FILE="$T/snapout" SNAP_DOCKER="$B/docker" "$@" \
    bash "$HERE/fastpi-container-snapshot.sh" > "$T/log" 2>&1; RC=$?
}
printf '/traefik unless-stopped\n/clamav-hostscan-run-1 no\n/cloudflared always\n/job on-failure\n' > "$T/inspect"; rm -f "$T/snapout"; snap
eq "running containers with restart always/unless-stopped, sorted" "cloudflared|traefik|0" "$(paste -sd'|' "$T/snapout")|$RC"
snap FAKE_DOCKER_FAIL=1
eq "docker fails: old snapshot kept, exit 1" "cloudflared|traefik|1" "$(paste -sd'|' "$T/snapout")|$RC"
: > "$T/inspect"; snap
eq "nothing running: empty snapshot" "0|0" "$(wc -c < "$T/snapout" | tr -d ' ')|$RC"

echo "repo: reloads use docker exec <c> kill -<SIG> 1 (docker kill -s marks a container manually stopped: no start at boot)"
hits=$(git -C "$HERE/../.." grep -nE 'docker kill (-s|--signal)[ =]?[A-Z]' -- . ':!docs/specs' ':!docs/roadmap.md' ':!Server/12-Auto-Reboot/test_fastpi_auto_reboot.sh' 2>&1)
eq "no docker kill -s / --signal in scripts and docs" "" "$hits"

echo "$PASS passed, $FAIL failed"
[ "$FAIL" = 0 ]
