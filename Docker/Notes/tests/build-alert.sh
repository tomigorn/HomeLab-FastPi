#!/usr/bin/env bash
# Tests for ../build-alert.sh: one Telegram message per failure streak, naming the page and the error line; a green build resets the streak.
set -uo pipefail
ALERT="$(dirname "$0")/../build-alert.sh"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
fails=0
cat > "$tmp/notify.sh" <<EOF2
#!/usr/bin/env bash
m=\$2
printf '%s\\n' "\${m//\$'\\n'/ }" >> "$tmp/sent"
EOF2
chmod +x "$tmp/notify.sh"
export NOTES_ALERT_NOTIFY="$tmp/notify.sh" NOTES_ALERT_STATE="$tmp/state" NOTES_ALERT_LOG="$tmp/log"

sent() { [ -f "$tmp/sent" ] && wc -l < "$tmp/sent" || echo 0; }
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: got '$2', want '$3'"; fails=$((fails + 1)); fi; }

printf 'noise\nbatch-backlog.md:12: a list needs a blank line before it\nfix the lines above\n' > "$tmp/log"
bash "$ALERT" fail
check "first failure sends one message" "$(sent)" 1
check "message names the page" "$(grep -c 'batch-backlog.md' "$tmp/sent")" 1
check "message has the error line" "$(grep -c 'a list needs a blank line' "$tmp/sent")" 1

bash "$ALERT" fail
check "second failure in the streak sends nothing" "$(sent)" 1

bash "$ALERT" ok
bash "$ALERT" fail
check "failure after a green build sends again" "$(sent)" 2

bash "$ALERT" ok
printf 'INFO build\nWARNING -  Doc file '"'"'x.md'"'"' contains a link '"'"'y.md'"'"', but the target is not found\nAborted with 1 warnings in strict mode!\n' > "$tmp/log"
bash "$ALERT" fail
check "mkdocs warning names its page" "$(tail -1 "$tmp/sent" | grep -c "x.md")" 1

bash "$ALERT" ok
printf '<b> & odd\n' > "$tmp/log"
bash "$ALERT" fail
check "log without a known error line still sends, html escaped" "$(tail -1 "$tmp/sent" | grep -c '&lt;b&gt;')" 1

[ "$fails" = 0 ] && echo "all ok" || { echo "$fails failed"; exit 1; }
