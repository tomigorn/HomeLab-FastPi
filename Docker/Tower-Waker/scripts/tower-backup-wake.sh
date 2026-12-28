#!/usr/bin/env bash
# Nightly backup wake (HomeLab-FastPi docs/specs/backups-on-tower.md): wakes tower at 03:55 for fastpi's (04:06) and beefy's (04:26) backups and the retention (05:07), and tells its idle-shutdown the window ends at 06:00.
# The window file is RAM on tower; the idle-shutdown counts it as busy until then, REST connections on 8009 as well. Usage: scripts/tower-backup-wake.sh (fastpi user timer tower-backup-wake.timer)
set -uo pipefail
SSH=${BW_SSH:-ssh -o BatchMode=yes -o ConnectTimeout=5 tower-direct}
WAKE=${BW_WAKE:-curl -fsS -m 5 -X POST -H X-Wake:1 http://192.168.1.2:9002/wake}
BOOT_WAIT=${BW_BOOT_WAIT:-600}
POLL=${BW_POLL:-15}
NOW=${BW_NOW:-$(date +%s)}
nap() { if [[ -n ${BW_NAP:-} ]]; then $BW_NAP "$1"; else sleep "$1"; fi; }
log() { echo "tower-backup-wake: $*"; }
remote() { $SSH "$@"; }

UNTIL=$(date -d "@$NOW" +%F); UNTIL=$(date -d "$UNTIL 06:00" +%s)
if (( NOW >= UNTIL )); then log "after 06:00: no backup window today"; exit 0; fi
if ! remote "mountpoint -q /mnt/disk1" < /dev/null 2>/dev/null; then
    log "tower asleep: waking it"
    $WAKE >/dev/null 2>&1 || log "wake request failed, waiting anyway"
    waited=0
    until remote "mountpoint -q /mnt/disk1" < /dev/null 2>/dev/null; do
        if (( waited >= BOOT_WAIT )); then log "tower did not come up within ${BOOT_WAIT} s: backups tonight will skip"; exit 1; fi
        nap "$POLL"; waited=$((waited + POLL))
    done
fi
echo "$UNTIL" | remote "cat > /var/local/backup-window-until" || { log "could not write the backup window on tower"; exit 1; }
log "tower up, backup window until $(date -d "@$UNTIL" +%H:%M)"
