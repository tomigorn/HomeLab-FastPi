#!/usr/bin/env bash
# Runs claude-remote-safe-restart against a fake HOME, /proc, cgroup and systemctl. Usage: ./test_claude_remote_safe_restart.sh
HERE=$(cd "$(dirname "$0")" && pwd)
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }
PROM=$W/textfile/claude_remote_restart.prom
CG=$W/cg/user.slice/claude-remote.service
CG2=$W/cg/user.slice/claude-remote@auto:-home-pi.service

mkdir -p "$W/bin" "$W/textfile" "$CG" "$CG2" "$W/home/.claude/projects/p" "$W/home/.local/share/claude/versions" "$W/home/.local/bin" "$W/proc/100" "$W/proc/200" "$W/proc/300" "$W/proc/400"
cat > "$W/bin/systemctl" <<'F'
#!/usr/bin/env bash
case "$*" in
  *list-units*) printf '%s\n' claude-remote.service 'claude-remote@auto:-home-pi.service' ;;
  *MainPID*) echo 100 ;;
  *ActiveEnterTimestamp*) echo "@${FAKE_START:-0}" ;;
  *ControlGroup*) echo "/user.slice/${@: -1}" ;;
  *restart*) echo "restart ${@: -1}" >> "$FAKE_LOG" ;;
esac
F
chmod +x "$W/bin/systemctl"
touch "$W/home/.local/share/claude/versions/2.1.0"
ln -s "$W/home/.local/share/claude/versions/2.1.0" "$W/home/.local/bin/claude"
ln -s "$W/home/.local/share/claude/versions/2.1.0" "$W/proc/100/exe"
echo "0::/user.slice/claude-remote.service" > "$W/proc/100/cgroup"
ln -s /usr/bin/node "$W/proc/200/exe"
printf 'node\0--test\0"x"\\y\0' > "$W/proc/200/cmdline"
printf 'PPid:\t1\n' > "$W/proc/100/status"
printf 'PPid:\t100\n' > "$W/proc/200/status"
ln -s /usr/bin/sleep "$W/proc/300/exe"; printf 'sleep\0003\0' > "$W/proc/300/cmdline"; printf 'PPid:\t1\n' > "$W/proc/300/status"
ln -s /usr/bin/bash "$W/proc/400/exe"; printf 'bash\0-c\0loop\0' > "$W/proc/400/cmdline"; printf 'PPid:\t300\n' > "$W/proc/400/status"

run() { PATH="$W/bin:$PATH" HOME="$W/home" PROC_ROOT="$W/proc" CGROUP_ROOT="$W/cg" TEXTFILE="$W/textfile" FAKE_LOG="$W/log" "$HERE/claude-remote-safe-restart" >/dev/null; }
metric() { grep "^claude_remote_restart_$1" "$PROM" 2>/dev/null; }
value() { metric "$1" | awk '{print $NF}'; }

echo 100 > "$CG/cgroup.procs"; : > "$CG2/cgroup.procs"; rm -f "$W/log"
ALL=$'restart claude-remote.service\nrestart claude-remote@auto:-home-pi.service'
run; rc=$?
[[ $rc == 0 && $(cat "$W/log" 2>/dev/null) == "$ALL" ]] && ok "idle: restarts every instance" || bad "idle: restarts every instance" "rc=$rc $(cat "$W/log" 2>/dev/null)"
[[ $(value deferred_since_timestamp_seconds) == 0 ]] && ok "idle: deferred_since is 0" || bad "idle: deferred_since is 0" "$(metric deferred_since)"
[[ $(value last_run_timestamp_seconds) -gt $(( $(date +%s) - 60 )) ]] && ok "writes last_run" || bad "writes last_run" "$(metric last_run)"

printf '100\n200\n' > "$CG/cgroup.procs"; rm -f "$W/log"
run; rc=$?
[[ $rc == 75 && ! -e $W/log ]] && ok "tool process: deferred, no restart" || bad "tool process: deferred" "rc=$rc"
since=$(value deferred_since_timestamp_seconds)
[[ $since -gt $(( $(date +%s) - 60 )) ]] && ok "first deferral: deferred_since is now" || bad "first deferral: deferred_since is now" "$since"
metric deferred_since | grep -q 'reason="processes",blocker="node --test \\"x\\"\\\\y"' && ok "names the blocking process, escaped" || bad "names the blocking process" "$(metric deferred_since)"

sed -i "s/ $since\$/ 1000/" "$PROM"
run; rc=$?
[[ $rc == 75 && $(value deferred_since_timestamp_seconds) == 1000 ]] && ok "later deferral keeps when it started" || bad "later deferral keeps start" "$(metric deferred_since)"

echo 100 > "$CG/cgroup.procs"; touch "$W/home/.claude/projects/p/s.jsonl"
run; rc=$?
[[ $rc == 75 && $(value deferred_since_timestamp_seconds) == 1000 ]] && metric deferred_since | grep -q 'reason="sessions"' && ok "active session: deferred, start kept" || bad "active session: deferred" "$(metric deferred_since)"

touch -d '2 hours ago' "$W/home/.claude/projects/p/s.jsonl"; rm -f "$W/log"
run; rc=$?
[[ $rc == 0 && $(cat "$W/log" 2>/dev/null) == "$ALL" && $(value deferred_since_timestamp_seconds) == 0 ]] && ok "idle again: restarts and clears deferred_since" || bad "idle again" "rc=$rc $(metric deferred_since)"

echo 200 > "$CG2/cgroup.procs"; rm -f "$W/log"
run; rc=$?
[[ $rc == 75 && ! -e $W/log ]] && ok "tool process in another instance: deferred" || bad "tool process in another instance" "rc=$rc"
: > "$CG2/cgroup.procs"

printf '100\n300\n400\n' > "$CG/cgroup.procs"; rm -f "$W/log"
run; rc=$?
[[ $rc == 0 && $(cat "$W/log" 2>/dev/null) == "$ALL" ]] && ok "orphaned leftovers (no live session above them): ignored, restarts" || bad "orphaned leftovers ignored" "rc=$rc"

printf '100\n200\n300\n' > "$CG/cgroup.procs"; printf 'PPid:\t200\n' > "$W/proc/400/status"; echo 400 >> "$CG/cgroup.procs"; rm -f "$W/log"
run; rc=$?
[[ $rc == 75 && ! -e $W/log ]] && ok "grandchild of a session: deferred" || bad "grandchild of a session" "rc=$rc"

sed -i "s/ [0-9]*\$/ 1000/" "$PROM"; FAKE_START=5000 run; rc=$?
since=$(value deferred_since_timestamp_seconds)
[[ $rc == 75 && $since -gt $(( $(date +%s) - 60 )) ]] && ok "units restarted since the deferral began (reboot): deferred_since starts over" || bad "deferral resets after unit restart" "$since"
echo 100 > "$CG/cgroup.procs"

rm -f "$PROM" "$W/log"
DRY_RUN=1 run; rc=$?
[[ $rc == 0 && ! -e $W/log && ! -e $PROM ]] && ok "DRY_RUN: no restart, no metrics" || bad "DRY_RUN" "rc=$rc"

echo "$PASS passed, $FAIL failed"
[[ $FAIL == 0 ]]
