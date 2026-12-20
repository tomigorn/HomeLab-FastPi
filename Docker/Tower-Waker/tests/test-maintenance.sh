#!/usr/bin/env bash
# Offline test of scripts/tower-maintenance.sh: fake tower (a directory), fake clock, fake wake/update/flash/notify.
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
SCRIPT=$HERE/../scripts/tower-maintenance.sh
W=$(mktemp -d "${TMPDIR:-/tmp}/tm-test.XXXXXX")
trap '[[ -n ${TM_KEEP:-} ]] || rm -rf "$W"' EXIT
pass=0 fail=0
ok() { echo "ok   $1"; pass=$((pass + 1)); }
bad() { echo "FAIL $1"; fail=$((fail + 1)); }
check() { if eval "$2"; then ok "$1"; else bad "$1 [$2]"; fi; }

NOW0=$(date -d '2026-12-19 03:20:00' +%s)   # a Saturday
TODAY=2026-12-19

# fake ssh: runs the command locally while the fake tower is up
cat > "$W/fakessh" <<'S'
#!/usr/bin/env bash
[[ -e $FAKE_UP ]] || exit 255
exec bash -c "$*"
S
# fake nap: advances the clock, boots the fake tower 100 s after a wake, then runs the scenario
cat > "$W/fakenap" <<'S'
#!/usr/bin/env bash
c=$(cat "$TM_CLOCK"); echo $((c + $1)) > "$TM_CLOCK"
t=$(( c + $1 - NOW0 ))
[[ -e $W/up.pending && $t -ge 100 ]] && touch "$W/up"
[[ -x $W/scen ]] && "$W/scen" "$t"
exit 0
S
cat > "$W/wake" <<'S'
#!/usr/bin/env bash
echo wake >> "$W/calls"
[[ ${WAKE_WORKS:-1} == 1 ]] && touch "$W/up.pending"
exit 0
S
cat > "$W/update" <<'S'
#!/usr/bin/env bash
echo update >> "$W/calls"
[[ ${UPDATE_RC:-0} == 0 ]] && echo "$TODAY" > "$W/update-done-day"
exit "${UPDATE_RC:-0}"
S
cat > "$W/flashcmd" <<'S'
#!/usr/bin/env bash
echo flash >> "$W/calls"
mkdir -p "$W/flash/$TODAY"
exit 0
S
cat > "$W/oscmd" <<'S'
#!/usr/bin/env bash
echo "os $*" >> "$W/calls"
[[ -e $W/tower/backup.log ]] && echo "os-after-backup" >> "$W/calls"
exit "${OS_RC:-0}"
S
cat > "$W/notify" <<'S'
#!/usr/bin/env bash
echo "$*" >> "$W/notified"
S
chmod +x "$W"/fakessh "$W"/fakenap "$W"/wake "$W"/update "$W"/flashcmd "$W"/notify "$W"/oscmd

# what a finished backup-local run leaves on tower
cat > "$W/write_backup" <<'S'
#!/usr/bin/env bash
mkdir -p "$W/tower/backup/db" "$W/tower/backup/nextcloud/$TODAY" "$W/tower/backup/appdata/$TODAY"
: > "$W/tower/backup/db/nextcloud-$TODAY.sql.gz"; : > "$W/tower/backup/db/globals-$TODAY.sql.gz"
echo "${1:-$TODAY} 03:50:11 === ok in 38s, 5.4T free on the array ===" > "$W/tower/backup.log"
S
chmod +x "$W/write_backup"

export W TODAY NOW0 FAKE_UP=$W/up
export TM_SSH="$W/fakessh" TM_NAP="$W/fakenap" TM_CLOCK="$W/clock" TM_WAKE="$W/wake" TM_UPDATE="$W/update" TM_FLASH="$W/flashcmd" TM_NOTIFY="$W/notify" TM_OS="$W/oscmd --apply"
export TM_INHIBIT="$W/tower/no-autoshutdown" TM_BACKUP_LOG="$W/tower/backup.log" TM_BACKUP_ROOT="$W/tower/backup"
export TM_FLASH_DEST="$W/flash" TM_UPDATE_DONE="$W/update-done-day" TM_STATE="$W/state" TM_PROM="$W/prom"
export TM_READY="test -d $W/tower/backup || test -d $W/tower"
export TM_CAP=7200 TM_POLL=60 TM_BOOT_WAIT=600

reset() { # reset <asleep|awake> <scenario body, $1 = seconds since start>
  rm -rf "$W/tower" "$W/flash" "$W/calls" "$W/notified" "$W/up.pending" "$W/up" "$W/held" "$W/state" "$W/update-done-day" "$W/prom"
  mkdir -p "$W/tower" "$W/flash" "$W/state"
  echo "$NOW0" > "$W/clock"
  [[ $1 == awake ]] && touch "$W/up"
  printf '#!/usr/bin/env bash\nt=$1\n%s\n' "$2" > "$W/scen"; chmod +x "$W/scen"
}
# shellcheck disable=SC2034 # RC is read in the check conditions, which run through eval
run() { "$SCRIPT" "$@" > "$W/out" 2>&1; RC=$?; }

# 1. asleep: wake, hold, wait for the backup, release
reset asleep 'if [[ -e $W/up && -e $W/tower/no-autoshutdown ]]; then touch $W/held; fi; if (( t >= 900 )); then $W/write_backup; fi'
run
check "asleep: success exit code" '[[ $RC == 0 ]]'
check "asleep: woke exactly once" '[[ $(grep -c wake "$W/calls") == 1 ]]'
check "asleep: inhibit held while waiting" '[[ -e $W/held ]]'
check "asleep: inhibit released at the end" '[[ ! -e $W/tower/no-autoshutdown && ! -e $W/state/inhibit-owned ]]'
check "asleep: update and flash ran" 'grep -q update "$W/calls" && grep -q flash "$W/calls"'
check "asleep: no Telegram" '[[ ! -e $W/notified ]]'
check "asleep: metrics ok" 'grep -q "^tower_maintenance_last_result 1" "$W/prom" && grep -q "^tower_maintenance_last_success_timestamp_seconds [0-9]\{10\}$" "$W/prom"'
check "asleep: ends when the backup is done, not at the cap" 'grep -q "^tower_maintenance_duration_seconds [0-9]\{3,4\}$" "$W/prom" && ! grep -q "^tower_maintenance_duration_seconds 7" "$W/prom"'

# 2. awake: no wake, a foreign inhibit stays
reset awake ':'
$W/write_backup; touch "$W/tower/no-autoshutdown"
run
check "awake: ok without a wake" '[[ $RC == 0 ]] && ! grep -q wake "$W/calls"'
check "awake: foreign inhibit untouched" '[[ -e $W/tower/no-autoshutdown ]]'

# 3. backup never finishes: hard cap, failure, one Telegram line, inhibit released
reset asleep ':'
run
check "cap: failure exit code" '[[ $RC == 1 ]]'
check "cap: inhibit released" '[[ ! -e $W/tower/no-autoshutdown && ! -e $W/state/inhibit-owned ]]'
check "cap: one Telegram line naming backup_local" '[[ $(wc -l < "$W/notified") == 1 ]] && grep -q backup_local "$W/notified"'
check "cap: metric failed, success time not advanced" 'grep -q "^tower_maintenance_last_result 0" "$W/prom" && grep -q "^tower_maintenance_last_success_timestamp_seconds 0" "$W/prom"'
check "cap: stopped at the hard cap" 'grep -q "^tower_maintenance_duration_seconds 7[0-9][0-9][0-9]$" "$W/prom"'

# 4. the wake does nothing
reset asleep ':'
WAKE_WORKS=0 run
check "no boot: failure naming wake" '[[ $RC == 1 ]] && grep -q wake "$W/notified"'
check "no boot: gives up after the boot wait, not the cap" 'grep -q "^tower_maintenance_duration_seconds [0-9]\{3\}$" "$W/prom"'
check "no boot: nothing to release" '[[ ! -e $W/state/inhibit-owned ]]'

# 5. updater fails: named, the run still ends once the rest is done
reset asleep 'if (( t >= 300 )); then $W/write_backup; fi'
UPDATE_RC=1 run
check "update failed: exit 1 and named" '[[ $RC == 1 ]] && grep -q update "$W/notified"'
check "update failed: does not wait for the cap" '! grep -q "^tower_maintenance_duration_seconds 7" "$W/prom"'
check "update failed: inhibit released" '[[ ! -e $W/tower/no-autoshutdown ]]'

# 6. yesterday's backup does not count
reset asleep 'if (( t >= 100 )); then $W/write_backup 2026-12-18; fi'
run
check "yesterday's log line is not done" '[[ $RC == 1 ]] && grep -q backup_local "$W/notified"'

# 7. dry run: checks only, changes nothing
reset asleep ':'
run --dry-run
check "dry-run asleep: touches nothing" '[[ $RC == 0 && ! -e $W/calls && ! -e $W/prom && ! -e $W/notified ]]'
reset awake ':'
$W/write_backup
run --dry-run
check "dry-run awake: reports, runs and writes nothing" '[[ $RC == 0 && ! -e $W/calls && ! -e $W/prom && ! -e $W/notified && ! -e $W/tower/no-autoshutdown ]] && grep -q "backup_local.*ok" "$W/out"'

# 8. --release removes only an inhibit this script set
reset awake ':'
touch "$W/tower/no-autoshutdown"; echo 1 > "$W/state/inhibit-owned"
run --release
check "release: own inhibit removed" '[[ ! -e $W/tower/no-autoshutdown && ! -e $W/state/inhibit-owned ]]'
touch "$W/tower/no-autoshutdown"
run --release
check "release: foreign inhibit stays" '[[ -e $W/tower/no-autoshutdown ]]'

# 9. Unraid OS update (may reboot) runs last, only once the backups are done
reset asleep 'if (( t >= 300 )); then $W/write_backup; fi'
run
check "os: ran once, with --apply" '[[ $(grep -c "^os --apply$" "$W/calls") == 1 ]]'
check "os: after the backups and the flash backup" 'grep -q os-after-backup "$W/calls" && [[ $(grep -n "^os" "$W/calls" | head -1 | cut -d: -f1) -gt $(grep -n "^flash" "$W/calls" | tail -1 | cut -d: -f1) ]]'
check "os: step metric ok" 'grep -q "^tower_maintenance_step_ok{step=\"os\"} 1$" "$W/prom"'
reset asleep 'if (( t >= 300 )); then $W/write_backup; fi'
OS_RC=1 run
check "os failed: exit 1, named, metric 0" '[[ $RC == 1 ]] && grep -q "os" "$W/notified" && grep -q "^tower_maintenance_step_ok{step=\"os\"} 0$" "$W/prom"'
reset asleep ':'
run
check "os: never while the backup is not done (cap)" '! grep -q "^os" "$W/calls"'

echo "$pass passed, $fail failed"
[[ $fail == 0 ]]
