#!/usr/bin/env bash
# Weekly maintenance wake of tower (Unraid): wakes it through the Waker, holds it awake until the jobs that only run while it is up have reported done (backup-local, flash backup, updater), runs the Unraid OS patch/minor update last (reboot + verification), then lets idle-shutdown power it off. Hard cap, Telegram one line on failure only, metrics for Prometheus.
# Spec: docs/specs/tower-weekly-maintenance.md. Timer: tower-maintenance.timer (Sat 03:20).
set -uo pipefail

usage() {
  cat <<'EOF'
Usage: tower-maintenance.sh             wake tower if asleep, hold it awake, wait for the jobs, release (the weekly timer runs this)
       tower-maintenance.sh --dry-run   only look: is tower up, which jobs are done today; wakes, runs, writes and alerts nothing
       tower-maintenance.sh --release   remove the no-autoshutdown file if this script set it (service ExecStopPost; a no-op otherwise)
Environment: TM_CAP (7200 s hard cap), TM_POLL (60), TM_BOOT_WAIT (600), TM_PROM, TM_STATE; the rest is for the tests (see tests/test-maintenance.sh).
Next: cat /var/lib/node-exporter/textfile/tower_maintenance.prom ; journalctl --user -u tower-maintenance.service
EOF
}
MODE=run
case "${1:-}" in
  -h|--help) usage; exit 0 ;;
  --dry-run) MODE=dry ;;
  --release) MODE=release ;;
  "") ;;
  *) usage >&2; exit 2 ;;
esac

SSH=${TM_SSH:-ssh -o BatchMode=yes -o ConnectTimeout=5 tower-direct}
WAKE=${TM_WAKE:-curl -fsS -m 5 -X POST -H X-Wake:1 http://192.168.1.2:9002/wake}
UPDATE=${TM_UPDATE:-$HOME/HomeLab-Unraid-Tower/bin/tower-update.sh --apply}
FLASH=${TM_FLASH:-$HOME/Projects/Docker/Tower-Waker/scripts/tower-flash-backup.sh}
# Unraid OS patch/minor + reboot + full verification (HomeLab-Unraid-Tower docs/updates.md); last, only once the backups are done
OS=${TM_OS:-$HOME/HomeLab-Unraid-Tower/bin/tower-os-update.sh --apply}
NOTIFY=${TM_NOTIFY:-$HOME/Projects/Docker/_global/scripts/notify.sh action}
INHIBIT=${TM_INHIBIT:-/boot/config/no-autoshutdown}
BLOG=${TM_BACKUP_LOG:-/tmp/user.scripts/tmpScripts/backup-local/log.txt}
BROOT=${TM_BACKUP_ROOT:-/mnt/disk1/backup}
FLASH_DEST=${TM_FLASH_DEST:-$HOME/backups/tower-flash}
UPDATE_DONE=${TM_UPDATE_DONE:-$HOME/.local/state/tower-update/done-day}
STATE=${TM_STATE:-$HOME/.local/state/tower-maintenance}
PROM=${TM_PROM:-/var/lib/node-exporter/textfile/tower_maintenance.prom}
CAP=${TM_CAP:-7200}
POLL=${TM_POLL:-60}
BOOT_WAIT=${TM_BOOT_WAIT:-600}
READY=${TM_READY:-mountpoint -q /mnt/disk1}

now() { if [[ -n ${TM_CLOCK:-} ]]; then cat "$TM_CLOCK"; else date +%s; fi; }
nap() { if [[ -n ${TM_NAP:-} ]]; then $TM_NAP "$1"; else sleep "$1"; fi; }
log() { echo "$(date '+%F %T') $*"; }
remote() { $SSH "$@" < /dev/null; }
mkdir -p "$STATE"

release() {
  [[ -e $STATE/inhibit-owned ]] || return 0
  if remote "rm -f $INHIBIT"; then rm -f "$STATE/inhibit-owned"; log "inhibit released"; else log "could not remove $INHIBIT on tower: remove it by hand"; fi
}

if [[ $MODE == release ]]; then release; exit 0; fi

START=$(now)
TODAY=$(date -d "@$START" +%F)

# the done-signals
backup_done() {
  remote "tail -n 12 $BLOG | grep -Eq '^$TODAY [0-9:]+ (=== ok in|backup for $TODAY already complete)' \
    && test -f $BROOT/db/nextcloud-$TODAY.sql.gz && test -f $BROOT/db/globals-$TODAY.sql.gz \
    && test -d $BROOT/nextcloud/$TODAY && test -d $BROOT/appdata/$TODAY && ! pgrep -x rsync >/dev/null" 2>/dev/null
}
flash_done() { [[ -d $FLASH_DEST/$TODAY ]]; }
update_done() { [[ $(cat "$UPDATE_DONE" 2>/dev/null) == "$TODAY" ]]; }

if [[ $MODE == dry ]]; then
  if ! remote true 2>/dev/null; then log "tower asleep: nothing checked (dry run never wakes it)"; exit 0; fi
  for s in backup_local flash_backup update; do
    case $s in backup_local) f=backup_done ;; flash_backup) f=flash_done ;; update) f=update_done ;; esac
    if $f; then log "$s: ok today"; else log "$s: not done today"; fi
  done
  exit 0
fi

exec 9> "$STATE/lock"
flock -n 9 || { log "another maintenance run is active"; exit 0; }

declare -A step=([wake]=0 [backup_local]=0 [flash_backup]=0 [update]=0 [os]=0)
update_ran=0 update_failed=0
result=0
log "start, cap ${CAP}s"

write_prom() { # write_prom <result 1|0>
  local prev ok_ts tmp
  prev=$(sed -n 's/^tower_maintenance_last_success_timestamp_seconds \([0-9]*\)$/\1/p' "$PROM" 2>/dev/null)
  ok_ts=${prev:-0}; (( $1 == 1 )) && ok_ts=$(now)
  mkdir -p "$(dirname "$PROM")"
  tmp=$(mktemp "$PROM.XXXXXX") || return 1
  {
    echo '# TYPE tower_maintenance_last_run_timestamp_seconds gauge'
    echo "tower_maintenance_last_run_timestamp_seconds $(now)"
    echo '# TYPE tower_maintenance_last_success_timestamp_seconds gauge'
    echo "tower_maintenance_last_success_timestamp_seconds $ok_ts"
    echo '# TYPE tower_maintenance_last_result gauge'
    echo "tower_maintenance_last_result $1"
    echo '# TYPE tower_maintenance_duration_seconds gauge'
    echo "tower_maintenance_duration_seconds $(( $(now) - START ))"
    echo '# TYPE tower_maintenance_step_ok gauge'
    for k in wake backup_local flash_backup update os; do echo "tower_maintenance_step_ok{step=\"$k\"} ${step[$k]}"; done
  } > "$tmp"
  chmod 0644 "$tmp"; mv "$tmp" "$PROM"
}

finish() {
  release
  local missing=() k
  for k in wake backup_local flash_backup update os; do [[ ${step[$k]} == 1 ]] || missing+=("$k"); done
  if (( ${#missing[@]} == 0 )); then
    write_prom 1; log "done, all jobs reported"
  else
    write_prom 0; log "FAILED, not done: ${missing[*]}"
    $NOTIFY "tower weekly maintenance FAILED: ${missing[*]} not done" || true
    result=1
  fi
}

# 1. awake, or wake it (Waker, documented way) and wait for the array: ssh answers before /mnt/disk1 is mounted
ready() { remote "$READY" 2>/dev/null; }
if ! remote true 2>/dev/null; then
  log "tower asleep: waking"
  $WAKE > /dev/null 2>&1 || log "wake request failed, waiting anyway"
  until ready; do
    (( $(now) - START >= BOOT_WAIT )) && break
    nap 10
  done
fi
if ready; then step[wake]=1; else log "tower did not come up within ${BOOT_WAIT}s"; finish; exit $result; fi

# 2. hold it awake: only a file this script created is removed again
if ! remote "test -e $INHIBIT"; then
  if remote "touch $INHIBIT"; then echo 1 > "$STATE/inhibit-owned"; log "inhibit set"; fi
fi

# 3. run what is ours, wait for what tower does itself
while :; do
  if (( update_ran == 0 )); then
    update_ran=1
    if $UPDATE >> "$STATE/update.log" 2>&1 && update_done; then step[update]=1; else update_failed=1; log "update step failed"; fi
  fi
  if [[ ${step[flash_backup]} == 0 ]]; then $FLASH >> "$STATE/flash.log" 2>&1; flash_done && step[flash_backup]=1; fi
  [[ ${step[backup_local]} == 1 ]] || { backup_done && step[backup_local]=1; }
  if [[ ${step[backup_local]} == 1 && ${step[flash_backup]} == 1 && ( ${step[update]} == 1 || $update_failed == 1 ) ]]; then break; fi
  if (( $(now) - START >= CAP )); then log "hard cap ${CAP}s reached"; break; fi
  nap "$POLL"
done

# 4. Unraid OS update last: it may reboot tower, so never while a backup could still be running
if [[ ${step[backup_local]} == 1 && ${step[flash_backup]} == 1 ]]; then
  if $OS >> "$STATE/os.log" 2>&1; then step[os]=1; else log "os update step failed (see $STATE/os.log)"; fi
else
  log "os update skipped: backups not done"
fi

finish
exit $result
