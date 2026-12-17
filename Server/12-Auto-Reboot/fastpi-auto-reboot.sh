#!/usr/bin/env bash
# Reboots fastpi only when a reboot is required and nothing is going on (README.md "Preconditions"); otherwise logs why and exits 0.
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
BUSY_UNITS=${AR_BUSY_UNITS:-fastpi-backup.service fastpi-restore-test.service beefy-repo-maint.service auto-update.service version-bump.service image-cleanup.service apt-daily.service apt-daily-upgrade.service}
NOW=${AR_NOW:-$(date +%s)}
UPTIME=${AR_UPTIME:-$(cut -d. -f1 /proc/uptime)}
DRY=0; [ "${1:-}" = --dry-run ] && DRY=1

if [ -z "${AR_REBOOT_CMD+x}" ]; then REBOOT_CMD="systemctl reboot"; else REBOOT_CMD=$AR_REBOOT_CMD; fi
if [ "$DRY" = 0 ] && [ "$(id -u)" != 0 ] && [ -z "${AR_REBOOT_CMD:-}" ]; then
  echo "auto-reboot: run as root (the service) or with --dry-run" >&2; exit 1
fi

reasons=(); keys=()
skip() { keys+=("$1"); reasons+=("$2"); }

pending_since=0
if [ -e "$REQ" ]; then
  pending_since=$(stat -c %Y "$REQ")
  grep -qE '^\*\*Batch [^*]* running' "$NOW_MD" 2>/dev/null && skip batch "batch running"
  [ -n "$(find "$CLAUDE_DIR" -name '*.jsonl' -newermt "@$((NOW - ACTIVE_MIN * 60))" -print -quit 2>/dev/null)" ] \
    && skip claude "claude session active in the last $ACTIVE_MIN min"
  for u in $BUSY_UNITS; do systemctl is-active --quiet "$u" && skip busy "$u active"; done
  pgrep -x restic >/dev/null && skip backup "restic running"
  [ -n "$(find "$LOCKS" -type f -newermt "@$((NOW - 1800))" -print -quit 2>/dev/null)" ] && skip backup "beefy backup writing (fresh lock in $LOCKS)"
  fuser /var/lib/dpkg/lock-frontend /var/lib/dpkg/lock /var/lib/apt/lists/lock /var/cache/apt/archives/lock >/dev/null 2>&1 && skip apt "apt/dpkg lock held"
  pgrep -f '(docker|docker-buildx|buildctl)( [^ ]+)* (build|buildx build|compose build)( |$)' >/dev/null && skip build "docker build running"
  [ "$UPTIME" -le 3600 ] && skip uptime "uptime $((UPTIME / 60)) min (needs > 60)"
  last=$(cat "$STATE/last-reboot" 2>/dev/null)
  [[ $last =~ ^[0-9]+$ ]] && [ $((NOW - last)) -lt 86400 ] && skip recent "last auto reboot $(( (NOW - last) / 3600 )) h ago (one per 24 h)"
  pcent=$(df --output=pcent / | tail -1 | tr -dc 0-9)
  [ "${pcent:-100}" -ge 95 ] && skip disk "root filesystem ${pcent:-?} % full"
  [[ ",$(findmnt -no OPTIONS /)," == *,ro,* ]] && skip readonly "root filesystem read-only"
else
  skip none "no reboot required"
fi

metrics() { # metrics <result> <reason>
  [ "$DRY" = 1 ] && return
  mkdir -p "$(dirname "$PROM")"
  printf '%s\n' "# HELP fastpi_auto_reboot_last_result Last fastpi-auto-reboot run: result rebooted or skipped, reason of the first skip." \
    "fastpi_auto_reboot_last_result{result=\"$1\",reason=\"$2\"} 1" \
    "fastpi_auto_reboot_last_run_timestamp_seconds $NOW" \
    "fastpi_auto_reboot_pending_since_timestamp_seconds $pending_since" > "$PROM.tmp" && mv "$PROM.tmp" "$PROM"
}

if [ ${#reasons[@]} -gt 0 ]; then
  msg=$(IFS=';'; echo "${reasons[*]}" | sed 's/;/; /g')
  [ "$DRY" = 1 ] && echo "dry run: skip: $msg" || echo "auto-reboot: skip: $msg"
  metrics skipped "${keys[0]}"
  exit 0
fi

pkgs=$(awk 'NF && !s[$0]++' "$REQ.pkgs" 2>/dev/null | paste -sd, | sed 's/,/, /g'); pkgs=${pkgs:-unknown packages}
if [ "$DRY" = 1 ]; then echo "dry run: would reboot for $pkgs"; exit 0; fi
echo "auto-reboot: rebooting for $pkgs"
$NOTIFY action "🔄 <b>fastpi reboots now</b>

• rebooting for ${pkgs//</&lt;}
• boot check follows in about 10 min" || echo "auto-reboot: Telegram failed, rebooting anyway" >&2
mkdir -p "$STATE"
echo "$NOW" > "$STATE/last-reboot"
metrics rebooted ""
$REBOOT_CMD
