#!/usr/bin/env bash
# Runs report-notify.sh against a fake sender and temp files. Usage: bash scripts/test_report_notify.sh
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }
calls() { [[ -e $T/sent.log ]] && grep -c '^CALL action$' "$T/sent.log" || echo 0; }

cat > "$T/send" <<EOF
#!/usr/bin/env bash
[[ -e "$T/fail" ]] && exit 1
printf 'CALL %s\n%s\n' "\$1" "\$2" >> "$T/sent.log"
EOF
chmod +x "$T/send"
export REPORTS="$T/reports.json" SEEN="$T/seen" SEND="$T/send" RUN_AS=""
S="$HERE/report-notify.sh"
report() { printf '{"id":"%s","user":"%s","title":"%s","reason":"%s","note":%s,"status":"%s"}' "$1" "$2" "$3" "$4" "$5" "${6:-open}"; }
store() { printf '{"next":9,"reports":[%s],"filed":{}}' "$(IFS=,; echo "$*")" > "$REPORTS"; }

store "$(report r1 jane 'Old Book' cover '""')"
bash "$S" >/dev/null 2>&1
[[ $(calls) == 0 ]] && ok "first install sends nothing" || bad "first install sends nothing" "$(calls)"
grep -qx r1 "$SEEN" && ok "first install marks existing reports as sent" || bad "first install marks existing reports as sent"

long=$(printf 'x%.0s' {1..300})
store "$(report r1 jane 'Old Book' cover '""')" "$(report r2 bob 'Dune <Part 1>' audio "\"cuts out & <b>stops</b> $long\\nsecond line\"")"
bash "$S" >/dev/null 2>&1
[[ $(calls) == 1 ]] && ok "new report: one message" || bad "new report: one message" "$(calls)"
msg=$(sed -n '2,$p' "$T/sent.log")
for want in "bob" "Dune &lt;Part 1&gt;" "Audio broken" "cuts out &amp; &lt;b&gt;stops&lt;/b&gt;" "https://books.holy-grail.ch/_hg/report/"; do
  grep -qF -- "$want" <<<"$msg" && ok "message has [$want]" || bad "message has [$want]" "$msg"
done
grep -qF "second line" <<<"$msg" && bad "only the note's first line" || ok "only the note's first line"
note_len=$(awk 'length > m { m = length } END { print m }' <<<"$msg")
(( note_len <= 260 )) && ok "lines stay short (note cut at 200)" || bad "lines stay short (note cut at 200)" "$note_len"

store "$(report r1 jane 'Old Book' cover '""' fixed)" "$(report r2 bob 'Dune' audio '"x"' progress)"
bash "$S" >/dev/null 2>&1
[[ $(calls) == 1 ]] && ok "status change or edit sends nothing" || bad "status change or edit sends nothing" "$(calls)"

touch "$T/fail"
store "$(report r2 bob 'Dune' audio '"x"')" "$(report r3 carol 'Emma' other '"no sound"')"
bash "$S" >/dev/null 2>&1 && bad "failed send exits non-zero" || ok "failed send exits non-zero"
grep -qx r3 "$SEEN" && bad "failed send is not marked as sent" || ok "failed send is not marked as sent"
rm "$T/fail"
bash "$S" >/dev/null 2>&1
[[ $(calls) == 2 ]] && ok "retried on the next change" || bad "retried on the next change" "$(calls)"
grep -qx r3 "$SEEN" && ok "sent after the retry" || bad "sent after the retry"

cp "$SEEN" "$T/seen.before"
echo '{broken' > "$REPORTS"
bash "$S" >/dev/null 2>&1 && bad "unreadable store exits non-zero" || ok "unreadable store exits non-zero"
cmp -s "$SEEN" "$T/seen.before" && ok "unreadable store leaves the sent list alone" || bad "unreadable store leaves the sent list alone"
[[ $(calls) == 2 ]] && ok "unreadable store sends nothing" || bad "unreadable store sends nothing"

rm -f "$REPORTS" "$SEEN" "$T/sent.log"
bash "$S" >/dev/null 2>&1 && ok "no store yet: nothing to do" || bad "no store yet: nothing to do"
[[ -e $SEEN && ! -s $SEEN ]] && ok "no store yet: empty sent list created" || bad "no store yet: empty sent list created"
store "$(report r1 jane 'First Ever' cover '""')"
bash "$S" >/dev/null 2>&1
[[ $(calls) == 1 ]] && ok "the very first report is sent" || bad "the very first report is sent" "$(calls)"

rm -f "$T/sent.log"
store "$(report r1 jane 'Old Book' cover '""' fixed)" "$(report r2 bob 'Dune' audio '"x"' progress)" "$(report r7 canary-test 'Test Book' cover '"Canary test"')" "$(report r8 bob 'Emma' cover '""')"
bash "$S" >/dev/null 2>&1
grep -q '^🧪 📚 <b>Audiobook problem report</b>' "$T/sent.log" && ok "a canary report is marked as a test" || bad "a canary report is marked as a test" "$(cat "$T/sent.log")"
[[ $(grep -c '^🧪' "$T/sent.log") == 1 ]] && ok "a real report is not marked" || bad "a real report is not marked" "$(cat "$T/sent.log")"

echo "pass $PASS fail $FAIL"
(( FAIL == 0 ))
