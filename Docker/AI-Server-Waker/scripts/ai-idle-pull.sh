#!/usr/bin/env bash
# Copies ai-server's idle verdict (ai-idle: what keeps it awake) and its health file (ai-health: Open WebUI, queue, mounts, ECC) into the node-exporter textfile dir; removes each when ai-server is down or sends nothing valid. Never wakes ai-server (ai-server-direct).
# Runs at second 30, between the minutely idle checks; a non-interactive ssh never counts as busy there anyway.
# One bad line rejects the whole copy (removed): only ai_idle_* / ai_boot_time_seconds (labels: reason on ai_idle_busy and ai_idle_last_busy_timestamp_seconds) and ai_health_* (labels: name, path).
set -u
DEST=${DEST:-/var/lib/node-exporter/textfile/ai_idle.prom}
HEALTH_DEST=${HEALTH_DEST:-/var/lib/node-exporter/textfile/ai_health.prom}
MAX_BYTES=65536

valid() {
    [[ $(stat -c %s "$1") -le $MAX_BYTES ]] || return 1
    grep -q '^ai_idle_updated_timestamp_seconds [0-9]' "$1" || return 1
    ! grep -vE '^(# (HELP|TYPE) (ai_idle_[a-z_]+|ai_boot_time_seconds) .*|ai_idle_busy\{reason="[a-z_]+"\} [01]|ai_idle_last_busy_timestamp_seconds\{reason="[a-z_]+"\} [0-9]+|(ai_idle_[a-z_]+|ai_boot_time_seconds) [0-9]+)$' "$1" | grep -q .
}

valid_health() {
    [[ $(stat -c %s "$1") -le $MAX_BYTES ]] || return 1
    grep -q '^ai_health_updated_timestamp_seconds [0-9]' "$1" || return 1
    ! grep -vE '^ai_health_[a-z0-9_]+(\{(name|path)="[a-z/-]+"\})? [0-9]+$' "$1" | grep -q .
}

# pull <remote file> <dest> <validator>
pull() {
    local tmp
    tmp=$(mktemp "$2.XXXXXX") || return 1
    if ssh -o BatchMode=yes -o ConnectTimeout=5 "${HOST:-ai-server-direct}" "head -c $((MAX_BYTES + 1)) $1" > "$tmp" 2>/dev/null && "$3" "$tmp"; then
        chmod 0644 "$tmp"
        mv "$tmp" "$2"
    else
        rm -f "$tmp" "$2"
    fi
}

pull /run/ai-idle.prom "$DEST" valid
pull /run/ai-health.prom "$HEALTH_DEST" valid_health
