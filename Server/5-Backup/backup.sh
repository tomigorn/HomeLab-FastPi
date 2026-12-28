#!/usr/bin/env bash
# Nightly encrypted restic backup of fastpi to tower's HDD (REST server, append-only, TLS pinned, own login; docs/specs/backups-on-tower.md). Runs as root from fastpi-backup.service.
# Retention, prune and check over SFTP with the maintenance key. Tower unreachable (asleep): exit 0 with status 2 in the metric; tower-backup-wake.timer wakes it at 03:55.
set -uo pipefail

CONF=/root/.config/restic
STAGE=${STAGE:-/var/lib/fastpi-backup-staging}
PROM=${PROM:-/var/lib/node-exporter/textfile/backup.prom}
LOCK=${LOCK:-/run/fastpi-backup.lock}
TOWER_TCP=${TOWER_TCP:-/dev/tcp/192.168.1.101/8009}
export RESTIC_PASSWORD_FILE=$CONF/fastpi.pass
export RESTIC_REPOSITORY=rest:https://192.168.1.101:8009/fastpi/
export RESTIC_REST_USERNAME=fastpi
export RESTIC_CACERT=$CONF/tower-rest.crt
export RESTIC_CACHE_DIR=/var/cache/restic
MREPO=sftp:root@192.168.1.101:/mnt/disk1/restic/fastpi
SSHC="ssh -i $CONF/tower_ed25519 -o IdentitiesOnly=yes -o BatchMode=yes -o ConnectTimeout=20 -o UserKnownHostsFile=$CONF/tower_known_hosts -o StrictHostKeyChecking=yes root@192.168.1.101 -s sftp"
DOM=${DOM:-$(date +%-d)}
ERRF=/run/fastpi-backup.err
D=/home/pi/Projects/Docker
V=/var/lib/docker/volumes
SQLITE_DBS=(
    "$D/Home-Assistant/config/home-assistant_v2.db"
    "$D/Home-Assistant/config/zigbee.db"
    "$D/WireguardVPN/wg-easy-v15/wg-easy.db"
    "$D/audiobookshelf/audiobookshelf/config/absdatabase.sqlite"
    "$D/Stonks/data/stonks.db"
    "$V/monitoring__grafana_grafana_data/_data/grafana.db"
    "$V/crowdsec_crowdsec_data/_data/crowdsec.db"
    "$V/wg-chores-v2_wg-chores-v2-data/_data/wg-chores.db"
    "$D/Audiobook-Requests/config/db.sqlite"
    /mnt/seagate-red/sabnzbd/config/admin/history1.db
    /mnt/seagate-red/prowlarr/config/prowlarr.db
    "$D/Navidrome/data/navidrome.db"
)
EXCLUDES=(
    --exclude '/home/pi/Projects/Docker/*/node_modules'
    --exclude '/home/pi/Projects/Docker/Traefik/traefik/logs'
    --exclude '/home/pi/Projects/Docker/Authentik/backups'
    --exclude '/home/pi/Projects/Docker/Home-Assistant/config/home-assistant.log*'
    --exclude '/home/pi/Projects/Docker/audiobookshelf/audiobookshelf/config/absdatabase.sqlite.*'
    --exclude '/home/pi/Projects/Docker/audiobookshelf/audiobookshelf/metadata/cache'
    --exclude '/home/pi/Projects/Docker/audiobookshelf/audiobookshelf/metadata/logs'
    --exclude '/home/pi/Projects/Docker/audiobookshelf/audiobookshelf/metadata/tmp'
    --exclude '/home/pi/Projects/Docker/audiobookshelf/audiobookshelf/metadata/streams'
    --exclude '/home/pi/Projects/Docker/Stonks/data/backups'
    --exclude "$V/adguard_adguardhome-data/_data/data/querylog.json*"
    --exclude "$V/adguard_adguardhome-data/_data/data/stats.db"
    --exclude "$V/wg-chores-v2_wg-chores-v2-data/_data/wg-chores.db*"
    --exclude '/var/lib/security-scan/trivy-cache'
    --exclude '/var/lib/security-scan/sbom'
    --exclude '/var/lib/security-scan/mirrors'
    --exclude '/mnt/seagate-red/sabnzbd/config/Downloads'
    --exclude '/mnt/seagate-red/sabnzbd/config/logs'
    --exclude '/mnt/seagate-red/qbittorrent/config/qBittorrent/logs'
    --exclude '/mnt/seagate-red/prowlarr/config/logs'
    --exclude '/mnt/seagate-red/prowlarr/config/logs.db*'
)
PATHS=(
    "$STAGE"
    /home/pi/Projects /home/pi/notes /home/pi/landingpage /home/pi/HomeLab-Unraid-Tower /home/pi/.ssh
    /home/pi/.claude/CLAUDE.md /home/pi/.claude/machine.md /home/pi/.claude/settings.json /home/pi/.claude/settings.local.json
    /home/pi/.claude/skills /home/pi/.claude/projects/-home-pi/memory
    /etc/ssh /etc/sudoers.d /etc/sysctl.d /etc/iptables /etc/docker /etc/systemd/system /etc/fstab /etc/cron.d /etc/hosts
    /var/lib/security-scan
    /mnt/seagate-red/qbittorrent/config /mnt/seagate-red/sabnzbd/config /mnt/seagate-red/prowlarr/config
    /home/pi/backups/tower-flash /var/lib/abr-bar /var/lib/due-dates
    "$V/crowdsec_crowdsec_config/_data" "$V/adguard_adguardhome-data/_data" "$V/docker_portainer_data/_data"
    "$V/mouse_mousehole/_data" "$V/mouse_port-updater-data/_data" "$V/mouse_gluetun-data/_data"
    "$V/monitoring__grafana_alertmanager_data/_data"
    "$V/wg-chores-v2_wg-chores-v2-data/_data"
)

if [ "${1:-}" = --list ]; then
    for db in "${SQLITE_DBS[@]}"; do echo "sqlite $db"; done
    for p in "${PATHS[@]}"; do echo "path $p"; done
    for ((i=1; i<${#EXCLUDES[@]}; i+=2)); do echo "exclude ${EXCLUDES[i]}"; done
    exit 0
fi

R() { RESTIC_REST_PASSWORD=$(cat "$CONF/tower-rest-fastpi.pass") restic "$@"; }
M() { restic -r "$MREPO" -o sftp.command="$SSHC" --retry-lock 20m "$@"; }

log() { echo "backup: $*"; }
STATUS=0 BYTES=0 ADDED=0 ERRORS=0
write_metric() {
    local now ok
    now=$(date +%s)
    ok=$(grep -s '^backup_last_success_timestamp_seconds ' "$PROM" | awk '{print $2}')
    [ "$STATUS" = 1 ] && ok=$now
    cat > "$PROM.tmp" <<EOM
# TYPE backup_last_run_timestamp_seconds gauge
backup_last_run_timestamp_seconds $now
# TYPE backup_last_success_timestamp_seconds gauge
backup_last_success_timestamp_seconds ${ok:-0}
# TYPE backup_last_status gauge
# 1 ok, 0 failed, 2 skipped (tower asleep), 3 skipped (a backup already running)
backup_last_status $STATUS
# TYPE backup_last_bytes_processed gauge
backup_last_bytes_processed $BYTES
# TYPE backup_last_bytes_added gauge
backup_last_bytes_added $ADDED
# TYPE backup_last_errors gauge
backup_last_errors $ERRORS
EOM
    chmod 644 "$PROM.tmp"; mv "$PROM.tmp" "$PROM"
}
# the stage belongs to the lock owner: take the lock before the cleanup trap exists
exec 9>"$LOCK"
if ! flock -n 9; then log "already running"; STATUS=3; write_metric; exit 0; fi
cleanup() { rm -rf "$STAGE"; write_metric; }
trap cleanup EXIT
trap 'log "terminated"; exit 1' TERM INT

if ! timeout 5 bash -c "< $TOWER_TCP" 2>/dev/null; then
    log "tower unreachable (asleep), skipped"
    STATUS=2
    exit 0
fi

umask 077
rm -rf "$STAGE"; install -d -m 700 "$STAGE" "$STAGE/sqlite" "$STAGE/dumps"
EXCL=(--exclude-caches)
for db in "${SQLITE_DBS[@]}"; do
    [ -f "$db" ] || { log "missing $db"; ERRORS=$((ERRORS+1)); continue; }
    install -d -m 700 "$STAGE/sqlite$(dirname "$db")"
    if ! sqlite3 "$db" ".timeout 30000" ".backup '$STAGE/sqlite$db'"; then
        log "sqlite backup failed: $db"; ERRORS=$((ERRORS+1)); continue
    fi
    EXCL+=(--exclude "$db" --exclude "$db-wal" --exclude "$db-shm")
done
EXCL+=("${EXCLUDES[@]}")

if ! docker exec authentik-postgresql sh -c 'pg_dump -U "$POSTGRES_USER" -d "$POSTGRES_DB" -Fc' > "$STAGE/dumps/authentik.pgdump" || [ ! -s "$STAGE/dumps/authentik.pgdump" ]; then
    log "authentik pg_dump failed"; ERRORS=$((ERRORS+1))
fi

EXISTING=(); for p in "${PATHS[@]}"; do [ -e "$p" ] && EXISTING+=("$p"); done

OUT=$(R backup --json --one-file-system --host fastpi --tag nightly "${EXCL[@]}" "${EXISTING[@]}" 2>"$ERRF")
RC=$?
SUM=$(printf '%s\n' "$OUT" | grep '"message_type":"summary"' | tail -1)
if [ -n "$SUM" ]; then
    BYTES=$(jq -r '.total_bytes_processed' <<<"$SUM"); ADDED=$(jq -r '.data_added' <<<"$SUM")
fi
# rc 3 = some source files unreadable (vanished temp files); snapshot exists
if [ $RC -ne 0 ] && [ $RC -ne 3 ]; then
    log "restic backup failed rc=$RC: $(tail -3 "$ERRF")"; ERRORS=$((ERRORS+1)); STATUS=0; exit 1
fi
[ $RC -eq 3 ] && { log "some files unreadable: $(head -3 "$ERRF")"; ERRORS=$((ERRORS+1)); }
log "snapshot done: processed=$BYTES added=$ADDED"

M forget --keep-daily 7 --keep-weekly 4 --keep-monthly 6 --group-by host,tags || { log "forget failed"; ERRORS=$((ERRORS+1)); }
DOW=$(date +%u)
if [ "$DOW" = 7 ]; then M prune || { log "prune failed"; ERRORS=$((ERRORS+1)); }; fi
# Wednesday: 10 % of the packs read; the first Wednesday of the month every pack (owner 2026-12-28)
if [ "$DOW" = 3 ] && [ "$DOM" -le 7 ]; then M check --read-data || { log "check failed"; ERRORS=$((ERRORS+1)); }
elif [ "$DOW" = 3 ]; then M check --read-data-subset=1/10 || { log "check failed"; ERRORS=$((ERRORS+1)); }; fi

[ "$ERRORS" -eq 0 ] && STATUS=1 || STATUS=0
log "finished status=$STATUS errors=$ERRORS"
[ "$STATUS" = 1 ]
