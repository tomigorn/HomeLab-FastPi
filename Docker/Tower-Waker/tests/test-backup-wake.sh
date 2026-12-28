#!/usr/bin/env bash
# tower-backup-wake.sh against a fake tower: wakes only when asleep, waits for the array, writes the window end. Usage: tests/test-backup-wake.sh
HERE=$(cd "$(dirname "$0")/.." && pwd)
S="$HERE/scripts/tower-backup-wake.sh"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }
cat > "$T/ssh" <<'STUB'
#!/usr/bin/env bash
echo "ssh $*" >> "$T/calls"
[[ -e $T/up ]] || exit 255
case "$*" in *"cat > /var/local/backup-window-until"*) cat > "$T/window" ;; esac
exit 0
STUB
cat > "$T/wake" <<'STUB'
#!/usr/bin/env bash
echo wake >> "$T/calls"; touch "$T/up"
STUB
chmod +x "$T/ssh" "$T/wake"
export T
run() { rm -f "$T/calls" "$T/window"; env BW_SSH="$T/ssh" BW_WAKE="$T/wake" BW_NAP=true BW_BOOT_WAIT=30 BW_POLL=10 "$@" "$S" > "$T/out" 2>&1; }

rm -f "$T/up"; run BW_NOW=$(date -d 'today 03:55' +%s)
grep -q wake "$T/calls" && [[ $(cat "$T/window") == "$(date -d 'today 06:00' +%s)" ]] && ok "asleep: woken, window until 06:00" || bad "asleep: woken, window until 06:00" "$(cat "$T/out" "$T/calls")"
touch "$T/up"; run BW_NOW=$(date -d 'today 03:55' +%s)
! grep -q wake "$T/calls" && [[ -s $T/window ]] && ok "awake: no wake, window written" || bad "awake: no wake, window written" "$(cat "$T/calls")"
rm -f "$T/up"; printf '#!/usr/bin/env bash\necho wake >> "$T/calls"\n' > "$T/wake"; run BW_NOW=$(date -d 'today 03:55' +%s); rc=$?
[[ $rc != 0 && ! -e $T/window ]] && grep -q "did not come up" "$T/out" && ok "never comes up: error, nothing written" || bad "never comes up: error, nothing written" "rc=$rc $(cat "$T/out")"
touch "$T/up"; run BW_NOW=$(date -d 'today 07:00' +%s)
[[ ! -e $T/window ]] && ok "after 06:00: no window" || bad "after 06:00: no window"
echo "passed $PASS, failed $FAIL"; [[ $FAIL == 0 ]]
