#!/usr/bin/env bash
# Runs scripts/ai-idle-pull.sh against a fake ssh. Usage: bash tests/test-idle-pull.sh
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }

cat > "$T/ssh" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$T/ssh.log"
[[ -n ${FAKE_DOWN:-} ]] && exit 255
case "${*: -1}" in
  "head -c 65537 /run/ai-idle.prom") cat "$T/src" ;;
  "head -c 65537 /run/ai-health.prom") cat "$T/hsrc" 2>/dev/null || exit 1 ;;
  *) exit 1 ;;
esac
STUB
chmod +x "$T/ssh"
export T PATH="$T:$PATH" DEST="$T/ai_idle.prom" HEALTH_DEST="$T/ai_health.prom"
S="$HERE/../scripts/ai-idle-pull.sh"
good() { printf '%s\n' '# TYPE ai_idle_busy gauge' 'ai_idle_busy{reason="ssh"} 1' 'ai_idle_last_busy_timestamp_seconds{reason="webui"} 1796003361' 'ai_idle_checks 0' 'ai_idle_required_checks 6' 'ai_boot_time_seconds 1795997248' 'ai_idle_updated_timestamp_seconds 1796003421' > "$T/src"; }

good; bash "$S"
grep -q '^ai_idle_busy{reason="ssh"} 1$' "$DEST" && grep -q '^ai_idle_last_busy_timestamp_seconds{reason="webui"} 1796003361$' "$DEST" && grep -q '^ai_boot_time_seconds ' "$DEST" && ok "copies the idle metrics" || bad "copies the idle metrics"
[[ $(stat -c %a "$DEST") == 644 ]] && ok "file 0644" || bad "file 0644" "$(stat -c %a "$DEST")"
grep -q 'ai-server-direct' "$T/ssh.log" && grep -q 'BatchMode=yes' "$T/ssh.log" && ok "direct ssh, never the waking alias" || bad "direct ssh, never the waking alias" "$(cat "$T/ssh.log")"

printf '%s\n' 'ai_idle_checks 3' 'node_load1 99' 'ai_idle_updated_timestamp_seconds 1' > "$T/src"; bash "$S"
[[ ! -e $DEST ]] && ok "a foreign metric rejects the copy" || bad "a foreign metric rejects the copy"
good; bash "$S"; printf '%s\n' 'ai_idle_checks{host="tower"} 3' 'ai_idle_updated_timestamp_seconds 1' > "$T/src"; bash "$S"
[[ ! -e $DEST ]] && ok "a host label rejects the copy" || bad "a host label rejects the copy"
good; bash "$S"; printf '%s\n' 'ai_idle_checks 3' > "$T/src"; bash "$S"
[[ ! -e $DEST ]] && ok "a copy without the update stamp is rejected" || bad "a copy without the update stamp is rejected"

good; bash "$S"; printf '%s\n' 'ai_idle_busy{reason="ssh"} 7' 'ai_idle_updated_timestamp_seconds 1' > "$T/src"; bash "$S"
[[ ! -e $DEST ]] && ok "a busy flag other than 0/1 rejects the copy" || bad "a busy flag other than 0/1 rejects the copy"

FAKE_DOWN=1 bash "$S"
[[ ! -e $DEST ]] && ok "ai-server asleep: metrics removed" || bad "ai-server asleep: metrics removed"
good; bash "$S"; [[ -e $DEST ]] && ok "ai-server back: metrics again" || bad "ai-server back: metrics again"
compgen -G "$T/ai_idle.prom.*" >/dev/null && bad "no temp files left" || ok "no temp files left"

printf '%s\n' 'ai_health_updated_timestamp_seconds 1797472049' 'ai_health_container_up{name="open-webui"} 1' 'ai_health_mounted{path="/srv/webui"} 0' 'ai_health_mce_7d 0' > "$T/hsrc"; good; bash "$S"
grep -q '^ai_health_mounted{path="/srv/webui"} 0$' "$HEALTH_DEST" && ok "copies the health metrics" || bad "copies the health metrics"
printf '%s\n' 'ai_health_updated_timestamp_seconds 1' 'node_load1 99' > "$T/hsrc"; bash "$S"
[[ ! -e $HEALTH_DEST ]] && ok "a foreign metric rejects the health copy" || bad "a foreign metric rejects the health copy"
[[ -e $DEST ]] && ok "idle copy unaffected by a bad health copy" || bad "idle copy unaffected by a bad health copy"
rm -f "$T/hsrc"; bash "$S"
[[ ! -e $HEALTH_DEST ]] && ok "no health file on ai-server: removed" || bad "no health file on ai-server: removed"

echo
echo "$PASS passed, $FAIL failed"
[[ $FAIL == 0 ]]
