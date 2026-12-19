#!/usr/bin/env bash
# Reboots fastpi only when a reboot is required and every check positively passes (README.md "Preconditions"); a check that cannot be evaluated skips. Otherwise logs why and exits 0.
# Usage: fastpi-auto-reboot.sh [--dry-run]   (--dry-run prints the decision, never reboots, writes nothing)
set -uo pipefail
REQ=${AR_REQUIRED:-/var/run/reboot-required}
NOW_MD=${AR_NOW_MD:-/home/pi/notes/docs/claude/now.md}
CLAUDE_DIR=${AR_CLAUDE_DIR:-/home/pi/.claude/projects}
ACTIVE_MIN=${AR_ACTIVE_MIN:-30}
STATE=${AR_STATE:-/var/lib/fastpi-auto-reboot}
PROM=${AR_PROM:-/var/lib/node-exporter/textfile/fastpi_auto_reboot.prom}
LOCKS=${AR_BEEFY_LOCKS:-/var/lib/beefy-backup/beefy/locks}
NOTIFY=${AR_NOTIFY:-runuser -u pi -- /home/pi/Projects/Docker/_global/scripts/notify.sh}
BUSY_UNITS=${AR_BUSY_UNITS:-fastpi-backup.service fastpi-restore-test.service beefy-repo-maint.service auto-update.service version-bump.service image-cleanup.service apt-daily.service apt-daily-upgrade.service vl-feeder-pass.service}
NOW=${AR_NOW:-$(date +%s)}
UPTIME=${AR_UPTIME-$(cut -d. -f1 /proc/uptime 2>/dev/null)}
BOOT_ID=${AR_BOOT_ID:-$(cat /proc/sys/kernel/random/boot_id 2>/dev/null)}
ROOT=${AR_ROOT:-$([ "$(id -u)" = 0 ] && echo 1 || echo 0)}
DRY=0; [ "${1:-}" = --dry-run ] && DRY=1

if [ -z "${AR_REBOOT_CMD+x}" ]; then REBOOT_CMD="systemctl reboot"; else REBOOT_CMD=$AR_REBOOT_CMD; fi
if [ "$DRY" = 0 ] && [ "$(id -u)" != 0 ] && [ -z "${AR_REBOOT_CMD:-}" ]; then
  echo "auto-reboot: run as root (the service) or with --dry-run" >&2; exit 1
fi

reasons=(); keys=()
skip() { keys+=("$1"); reasons+=("$2"); }
cannot() { skip cannot "cannot check $1"; }
num() { [[ ${1:-} =~ ^[0-9]+$ ]]; }

pending_since=0
if [ -e "$REQ" ]; then
  pending_since=$(stat -c %Y "$REQ" 2>/dev/null); num "$pending_since" || pending_since=0

  if [ -f "$NOW_MD" ] && [ -r "$NOW_MD" ] && lines=$(cat "$NOW_MD" 2>/dev/null); then
    grep '^\*\*' <<<"$lines" | grep -i 'batch' | grep -i 'running' | grep -qvi 'no batch running' && skip batch "batch running"
  else cannot "now.md ($NOW_MD)"; fi

  if [ -d "$CLAUDE_DIR" ] && [ -r "$CLAUDE_DIR" ] && fresh=$(find "$CLAUDE_DIR" -name '*.jsonl' -newermt "@$((NOW - ACTIVE_MIN * 60))" -print -quit 2>/dev/null); then
    [ -n "$fresh" ] && skip claude "claude session active in the last $ACTIVE_MIN min"
  else cannot "claude transcripts ($CLAUDE_DIR)"; fi

  for u in $BUSY_UNITS; do
    st=$(systemctl is-active "$u" 2>/dev/null)
    case "$st" in
      inactive|failed) ;;
      active|activating|deactivating|reloading|refreshing) skip busy "$u active" ;;
      *) cannot "$u" ;;
    esac
  done

  pgrep -x restic >/dev/null; rc=$?
  case $rc in 0) skip backup "restic running" ;; 1) ;; *) cannot "restic" ;; esac

  if [ -d "$LOCKS" ] && [ -r "$LOCKS" ] && fresh=$(find "$LOCKS" -type f -newermt "@$((NOW - 1800))" -print -quit 2>/dev/null); then
    [ -n "$fresh" ] && skip backup "beefy backup writing (fresh lock in $LOCKS)"
  else cannot "beefy backup lock ($LOCKS)"; fi

  if [ "$ROOT" != 1 ]; then cannot "apt/dpkg lock (needs root)"
  else
    err=$(fuser /var/lib/dpkg/lock-frontend /var/lib/dpkg/lock 2>&1 >/dev/null); rc=$?
    for f in /var/lib/apt/lists/lock /var/cache/apt/archives/lock; do [ -e "$f" ] && { e=$(fuser "$f" 2>&1 >/dev/null) || :; [ -n "$e" ] && err+=$e; fuser "$f" >/dev/null 2>&1 && rc=0; }; done
    if [ $rc = 0 ]; then skip apt "apt/dpkg lock held"
    elif [ -n "$err" ]; then cannot "apt/dpkg lock ($err)"; fi
  fi

  pgrep -f '(docker|docker-buildx|buildctl)( [^ ]+)* (build|buildx build|compose build)( |$)' >/dev/null; rc=$?
  case $rc in 0) skip build "docker build running" ;; 1) ;; *) cannot "docker build" ;; esac

  if num "$UPTIME"; then [ "$UPTIME" -le 3600 ] && skip uptime "uptime $((UPTIME / 60)) min (needs > 60)"
  else cannot "uptime"; fi

  if [ -e "$STATE/last-reboot" ]; then
    last=$(cut -d' ' -f1 "$STATE/last-reboot" 2>/dev/null)
    if num "$last"; then [ $((NOW - last)) -lt 86400 ] && skip recent "last auto reboot $(( (NOW - last) / 3600 )) h ago (one per 24 h)"
    else cannot "last auto reboot ($STATE/last-reboot)"; fi
  fi

  pcent=$(df --output=pcent / 2>/dev/null | tail -1 | tr -d ' %')
  if num "$pcent"; then [ "$pcent" -ge 95 ] && skip disk "root filesystem $pcent % full"
  else cannot "root filesystem use"; fi

  if opts=$(findmnt -no OPTIONS / 2>/dev/null) && [ -n "$opts" ]; then
    [[ ",$opts," == *,ro,* ]] && skip readonly "root filesystem read-only"
  else cannot "root filesystem mode"; fi
else
  skip none "no reboot required"
fi

metrics() { # metrics <result> <reason>
  [ "$DRY" = 1 ] && return
  mkdir -p "$(dirname "$PROM")" 2>/dev/null
  printf '%s\n' "# HELP fastpi_auto_reboot_last_result Last fastpi-auto-reboot run: result rebooted or skipped, reason of the first skip." \
    "fastpi_auto_reboot_last_result{result=\"$1\",reason=\"$2\"} 1" \
    "fastpi_auto_reboot_last_run_timestamp_seconds $NOW" \
    "fastpi_auto_reboot_pending_since_timestamp_seconds $pending_since" > "$PROM.tmp" 2>/dev/null && mv "$PROM.tmp" "$PROM"
}

if [ ${#reasons[@]} -gt 0 ]; then
  msg=$(IFS=';'; echo "${reasons[*]}" | sed 's/;/; /g')
  [ "$DRY" = 1 ] && echo "dry run: skip: $msg" || echo "auto-reboot: skip: $msg"
  metrics skipped "${keys[0]}"
  exit 0
fi

pkgs=$(awk 'NF && !s[$0]++' "$REQ.pkgs" 2>/dev/null | paste -sd, | sed 's/,/, /g'); pkgs=${pkgs:-unknown packages}
if [ "$DRY" = 1 ]; then echo "dry run: would reboot for $pkgs"; exit 0; fi

if ! { mkdir -p "$STATE" && echo "$NOW $BOOT_ID" > "$STATE/last-reboot.tmp" && mv "$STATE/last-reboot.tmp" "$STATE/last-reboot"; } 2>/dev/null; then
  echo "auto-reboot: state write failed, not rebooting" >&2
  metrics skipped state
  $NOTIFY action "⚠️ <b>fastpi auto reboot: state write failed</b>

• not rebooted; $STATE/last-reboot cannot be written
• reboot still required for ${pkgs//</&lt;}" || :
  exit 1
fi
echo "auto-reboot: rebooting for $pkgs"
$NOTIFY action "🔄 <b>fastpi reboots now</b>

• rebooting for ${pkgs//</&lt;}
• boot check follows in about 10 min" || echo "auto-reboot: Telegram failed, rebooting anyway" >&2
metrics rebooted ""
$REBOOT_CMD
