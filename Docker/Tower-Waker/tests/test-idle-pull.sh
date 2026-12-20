#!/usr/bin/env bash
# Runs scripts/tower-idle-pull.sh against a fake ssh. Usage: bash tests/test-idle-pull.sh
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }

cat > "$T/ssh" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$T/ssh.log"
[[ -n ${FAKE_DOWN:-} ]] && exit 255
[[ "${*: -1}" == "head -c 65537 /var/local/tower-idle.prom" ]] && cat "$T/src" || exit 1
STUB
chmod +x "$T/ssh"
export T PATH="$T:$PATH" DEST="$T/tower_idle.prom"
S="$HERE/../scripts/tower-idle-pull.sh"
good() { printf '%s\n' '# TYPE tower_idle_busy gauge' 'tower_idle_busy{reason="ssh"} 1' 'tower_idle_checks 0' 'tower_idle_required_checks 6' 'tower_boot_time_seconds 1795997248' 'tower_idle_updated_timestamp_seconds 1796003421' > "$T/src"; }

good; bash "$S"
grep -q '^tower_idle_busy{reason="ssh"} 1$' "$DEST" && grep -q '^tower_boot_time_seconds ' "$DEST" && ok "copies the idle metrics" || bad "copies the idle metrics"
[[ $(stat -c %a "$DEST") == 644 ]] && ok "file 0644" || bad "file 0644" "$(stat -c %a "$DEST")"
grep -q 'tower-direct' "$T/ssh.log" && grep -q 'BatchMode=yes' "$T/ssh.log" && ok "direct ssh, never the waking alias" || bad "direct ssh, never the waking alias" "$(cat "$T/ssh.log")"

printf '%s\n' 'tower_idle_checks 3' 'node_load1 99' 'tower_idle_updated_timestamp_seconds 1' > "$T/src"; bash "$S"
[[ ! -e $DEST ]] && ok "a foreign metric rejects the copy" || bad "a foreign metric rejects the copy"
good; bash "$S"; printf '%s\n' 'tower_idle_checks{host="beefy"} 3' 'tower_idle_updated_timestamp_seconds 1' > "$T/src"; bash "$S"
[[ ! -e $DEST ]] && ok "a host label rejects the copy" || bad "a host label rejects the copy"
good; bash "$S"; printf '%s\n' 'tower_idle_checks 3' > "$T/src"; bash "$S"
[[ ! -e $DEST ]] && ok "a copy without the update stamp is rejected" || bad "a copy without the update stamp is rejected"

FAKE_DOWN=1 bash "$S"
[[ ! -e $DEST ]] && ok "tower asleep: metrics removed" || bad "tower asleep: metrics removed"
good; bash "$S"; [[ -e $DEST ]] && ok "tower back: metrics again" || bad "tower back: metrics again"
compgen -G "$T/tower_idle.prom.*" >/dev/null && bad "no temp files left" || ok "no temp files left"

echo
echo "$PASS passed, $FAIL failed"
[[ $FAIL == 0 ]]
