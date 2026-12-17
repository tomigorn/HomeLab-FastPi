#!/usr/bin/env bash
# Tests for scripts/ai-server-maintenance.sh with a fake ai-server (ssh), fake clock and nap. fastpi: bash tests/test-ai-server-maintenance.sh
set -uo pipefail
S=$(cd "$(dirname "$0")/.." && pwd)/scripts/ai-server-maintenance.sh
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
pass=0 fail=0
ok() { if eval "$2"; then echo "  ok   $1"; pass=$((pass + 1)); else echo "  FAIL $1"; fail=$((fail + 1)); fi; }

# fake ssh: "up" file = reachable; update-status prints $T/<case>/status once the clock passes "ready-at"
cat > "$T/ssh" <<'EOF'
#!/bin/bash
c=$CASE_DIR
[[ -e $c/up ]] || exit 255
case "$*" in
  *"ai-ops health"*) echo ai_idle_dry_run 0 ;;
  *"ai-ops update-status"*) (( $(cat $c/clock) >= $(cat $c/ready-at 2>/dev/null || echo 0) )) && cat $c/status ;;
esac
EOF
cat > "$T/nap" <<'EOF'
#!/bin/bash
c=$CASE_DIR; echo $(( $(cat $c/clock) + $1 )) > $c/clock
[[ -e $c/wake-requested && ! -e $c/up ]] && (( $(cat $c/clock) >= $(cat $c/boot-at) )) && touch $c/up
exit 0
EOF
printf '#!/bin/bash\ntouch "$CASE_DIR/wake-requested"\n' > "$T/wake"
chmod +x "$T/ssh" "$T/nap" "$T/wake"

status() { # status <run ts> <images os reboot> [extra lines]
  local s=$2
  printf 'ai_update_last_run_timestamp_seconds %s\nai_update_rebooting 0\n' "$1"
  printf 'ai_update_step_ok{step="images"} %s\nai_update_step_ok{step="os"} %s\nai_update_step_ok{step="reboot"} %s\n' ${s//,/ }
  printf 'ai_update_images{result="rolled_back"} 0\nai_update_pending{kind="image",item="Open-WebUI",have="0.14.0",want="0.14.1"} 1\n'
  [[ -n ${3:-} ]] && printf '%s\n' "$3"
}
run() { # run <case>: uses $T/<case>/{up,status,...}
  local c=$T/$1; export CASE_DIR=$c
  [[ -e $c/clock ]] || echo 1000 > "$c/clock"
  AM_SSH="$T/ssh" AM_WAKE="$T/wake" AM_CLOCK="$c/clock" AM_NAP="$T/nap" AM_PROM="$c/out.prom" AM_STATE="$c/state" \
    AM_CAP=3600 AM_POLL=60 AM_BOOT_WAIT=600 bash "$S" > "$c/log" 2>&1
  echo $? > "$c/rc"
}
prom() { cat "$T/$1/out.prom" 2>/dev/null; }
mk() { mkdir -p "$T/$1"; }

echo "== awake, clean run"
mk clean; touch $T/clean/up; status 1100 1,1,1 > $T/clean/status; echo 1100 > $T/clean/ready-at
run clean
ok "exit 0" '[[ $(cat $T/clean/rc) == 0 ]]'
ok "result 1, success stamped" 'prom clean | grep -q "^ai_server_maintenance_last_result 1" && prom clean | grep -qE "^ai_server_maintenance_last_success_timestamp_seconds [1-9]"'
ok "all five steps ok" '[[ $(prom clean | grep -c "ai_server_maintenance_step_ok{step=\"[a-z]*\"} 1") == 5 ]]'
ok "one-way item republished" 'prom clean | grep -q "^ai_server_update_pending{kind=\"image\",item=\"Open-WebUI\",have=\"0.14.0\",want=\"0.14.1\"} 1"'
ok "never woke it" '[[ ! -e $T/clean/wake-requested ]]'

echo "== asleep: woken, then a rollback"
mk rb; echo 1200 > $T/rb/boot-at; status 1300 0,1,1 'ai_update_images{result="rolled_back"} 1' > $T/rb/status; echo 1300 > $T/rb/ready-at
run rb
ok "woke it" '[[ -e $T/rb/wake-requested ]] && prom rb | grep -q "step=\"wake\"} 1"'
ok "result 0, images step failed" 'prom rb | grep -q "^ai_server_maintenance_last_result 0" && prom rb | grep -q "step=\"images\"} 0"'
ok "rolled back count republished" 'prom rb | grep -q "^ai_server_update_images{result=\"rolled_back\"} 1"'
ok "success stamp stays 0" 'prom rb | grep -q "^ai_server_maintenance_last_success_timestamp_seconds 0"'

echo "== never comes up"
mk dead; echo 999999 > $T/dead/boot-at
run dead
ok "wake step failed, exit 1" 'prom dead | grep -q "step=\"wake\"} 0" && [[ $(cat $T/dead/rc) == 1 ]]'

echo "== an old result only (the timer did not run)"
mk old; touch $T/old/up; status 900 1,1,1 > $T/old/status
run old
ok "hits the cap, steps not ok" 'grep -q "hard cap" $T/old/log && prom old | grep -q "step=\"images\"} 0" && prom old | grep -q "^ai_server_maintenance_last_result 0"'

echo "== reboot, then unhealthy"
mk bad; touch $T/bad/up; status 1100 1,1,1 $'ai_update_boot_healthy 0\nai_update_boot_checked_timestamp_seconds 1150' > $T/bad/status; echo 1100 > $T/bad/ready-at
run bad
ok "healthy step failed" 'prom bad | grep -q "step=\"healthy\"} 0" && [[ $(cat $T/bad/rc) == 1 ]]'

echo "== reboot, healthy again"
mk good; touch $T/good/up; status 1100 1,1,1 $'ai_update_boot_healthy 1\nai_update_boot_checked_timestamp_seconds 1150' > $T/good/status; echo 1100 > $T/good/ready-at
run good
ok "all ok" '[[ $(cat $T/good/rc) == 0 ]] && prom good | grep -q "step=\"healthy\"} 1"'

echo "== usage"
ok "unknown option exits 2" 'bash $S --nope >/dev/null 2>&1; [[ $? == 2 ]]'
echo "ai-server-maintenance: $pass passed, $fail failed"
(( fail == 0 ))
