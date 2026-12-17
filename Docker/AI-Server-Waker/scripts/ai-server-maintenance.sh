#!/usr/bin/env bash
# Weekly maintenance wake of ai-server: wakes it through the Waker before its own ai-update.timer (Sat 03:45), waits for that run (and its reboot check) to report through `sudo ai-ops update-status`, writes ai_server_maintenance.prom for Prometheus. ai-server powers itself off again (ai-idle, 30 min).
# Spec: HomeLab-AI-Server docs/specs/same-setup-as-fastpi.md. Timer: ai-server-maintenance.timer (Sat 03:30). Alerts: grafana/prometheus/rules/ai-server-maintenance.yml.
set -uo pipefail

usage() {
  cat <<'EOF'
Usage: ai-server-maintenance.sh            wake ai-server if asleep, wait for its weekly update, write the metrics (the weekly timer runs this)
       ai-server-maintenance.sh --dry-run  only look: is ai-server up, its last update result; wakes and writes nothing
Environment: AM_CAP (9000 s hard cap), AM_POLL (60), AM_BOOT_WAIT (600), AM_PROM; the rest is for the tests (tests/test-ai-server-maintenance.sh).
Next: cat /var/lib/node-exporter/textfile/ai_server_maintenance.prom ; journalctl --user -u ai-server-maintenance.service
EOF
}
MODE=run
case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  --dry-run) MODE=dry ;;
  "") ;;
  *) usage >&2; exit 2 ;;
esac

SSH=${AM_SSH:-ssh -o BatchMode=yes -o ConnectTimeout=5 ai-server-ops}
WAKE=${AM_WAKE:-curl -fsS -m 5 -X POST -H X-Wake:1 http://192.168.1.2:9003/wake}
PROM=${AM_PROM:-/var/lib/node-exporter/textfile/ai_server_maintenance.prom}
STATE=${AM_STATE:-$HOME/.local/state/ai-server-maintenance}
CAP=${AM_CAP:-9000}
POLL=${AM_POLL:-60}
BOOT_WAIT=${AM_BOOT_WAIT:-600}

now() { if [[ -n ${AM_CLOCK:-} ]]; then cat "$AM_CLOCK"; else date +%s; fi; }
nap() { if [[ -n ${AM_NAP:-} ]]; then $AM_NAP "$1"; else sleep "$1"; fi; }
log() { echo "$(date '+%F %T') $*"; }
remote() { $SSH "$@" < /dev/null; }
up() { remote sudo ai-ops health > /dev/null 2>&1; }
status() { remote sudo ai-ops update-status 2>/dev/null; }
val() { sed -n "s/^$1 \([0-9.]*\)\$/\1/p" <<<"$2" | head -1; }
mkdir -p "$STATE"

if [[ $MODE == dry ]]; then
  if ! up; then log "ai-server asleep: nothing checked (dry run never wakes it)"; exit 0; fi
  s=$(status); [[ -n $s ]] || { log "no update result on ai-server yet"; exit 0; }
  log "last run $(date -d "@$(val ai_update_last_run_timestamp_seconds "$s")" '+%F %T'), steps: $(grep '^ai_update_step_ok' <<<"$s" | sed 's/.*step="\([a-z]*\)"} /\1=/' | xargs)"
  exit 0
fi

exec 9> "$STATE/lock"
flock -n 9 || { log "another maintenance run is active"; exit 0; }
START=$(now)
declare -A step=([wake]=0 [images]=0 [os]=0 [reboot]=0 [healthy]=0)
log "start, cap ${CAP}s"

write_prom() { # write_prom <result 1|0> <ai-server status text>
  local prev ok_ts tmp k
  prev=$(sed -n 's/^ai_server_maintenance_last_success_timestamp_seconds \([0-9]*\)$/\1/p' "$PROM" 2>/dev/null)
  ok_ts=${prev:-0}; (( $1 == 1 )) && ok_ts=$(now)
  mkdir -p "$(dirname "$PROM")"
  tmp=$(mktemp "$PROM.XXXXXX") || return 1
  {
    echo '# TYPE ai_server_maintenance_last_run_timestamp_seconds gauge'
    echo "ai_server_maintenance_last_run_timestamp_seconds $(now)"
    echo '# TYPE ai_server_maintenance_last_success_timestamp_seconds gauge'
    echo "ai_server_maintenance_last_success_timestamp_seconds $ok_ts"
    echo '# TYPE ai_server_maintenance_last_result gauge'
    echo "ai_server_maintenance_last_result $1"
    echo '# TYPE ai_server_maintenance_duration_seconds gauge'
    echo "ai_server_maintenance_duration_seconds $(( $(now) - START ))"
    echo '# TYPE ai_server_maintenance_step_ok gauge'
    for k in wake images os reboot healthy; do echo "ai_server_maintenance_step_ok{step=\"$k\"} ${step[$k]}"; done
    echo '# TYPE ai_server_update_images gauge'
    grep -E '^ai_update_images\{result="[a-z_]+"\} [0-9]+$' <<<"$2" | sed 's/^ai_update_images/ai_server_update_images/'
    echo '# TYPE ai_server_update_pending gauge'
    grep -E '^ai_update_pending\{' <<<"$2" | sed 's/^ai_update_pending/ai_server_update_pending/'
  } > "$tmp"
  chmod 0644 "$tmp"; mv "$tmp" "$PROM"
}

finish() { # finish <status text>
  local missing=() k
  for k in wake images os reboot healthy; do [[ ${step[$k]} == 1 ]] || missing+=("$k"); done
  if (( ${#missing[@]} == 0 )); then write_prom 1 "$1"; log "done, all steps ok"; exit 0; fi
  write_prom 0 "$1"; log "FAILED, not ok: ${missing[*]}"; exit 1
}

# 1. awake, or wake it (Waker, documented way) and wait for ssh
if ! up; then
  log "ai-server asleep: waking"
  $WAKE > /dev/null 2>&1 || log "wake request failed, waiting anyway"
  until up; do (( $(now) - START >= BOOT_WAIT )) && break; nap 10; done
fi
if up; then step[wake]=1; else log "ai-server did not come up within ${BOOT_WAIT}s"; finish ""; fi

# 2. wait for ai-update.timer's run (and, after its reboot, the boot check) to report
s=""
while :; do
  s=$(status)
  run=$(val ai_update_last_run_timestamp_seconds "$s")
  if [[ -n $run ]] && (( ${run%.*} >= START )); then
    if [[ $(val ai_update_rebooting "$s") != 1 ]]; then
      booted=$(val ai_update_boot_checked_timestamp_seconds "$s")
      if [[ -n $booted ]] && (( ${booted%.*} >= START )); then
        [[ $(val ai_update_boot_healthy "$s") == 1 ]] && step[healthy]=1 || log "after the update reboot: checks FAIL"
      else
        up && step[healthy]=1
      fi
      break
    fi
  fi
  if (( $(now) - START >= CAP )); then log "hard cap ${CAP}s reached: no finished update run"; break; fi
  nap "$POLL"
done
for k in images os reboot; do [[ $(grep -c "^ai_update_step_ok{step=\"$k\"} 1\$" <<<"$s") == 1 && -n ${run:-} ]] && (( ${run%.*} >= START )) && step[$k]=1; done
finish "$s"
