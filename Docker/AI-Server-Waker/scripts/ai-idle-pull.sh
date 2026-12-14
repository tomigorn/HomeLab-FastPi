#!/usr/bin/env bash
# Copies ai-server's idle verdict (ai-idle: what keeps it awake) into the node-exporter textfile dir; removes it when ai-server is down or sends nothing valid. Never wakes ai-server (ai-server-direct).
# Runs at second 30, between the minutely idle checks; a non-interactive ssh never counts as busy there anyway.
# One bad line rejects the whole copy (removed): only ai_idle_* / ai_boot_time_seconds, no labels except reason.
set -u
DEST=${DEST:-/var/lib/node-exporter/textfile/ai_idle.prom}
SRC=/run/ai-idle.prom
MAX_BYTES=65536

valid() {
    [[ $(stat -c %s "$1") -le $MAX_BYTES ]] || return 1
    grep -q '^ai_idle_updated_timestamp_seconds [0-9]' "$1" || return 1
    ! grep -vE '^(# (HELP|TYPE) (ai_idle_[a-z_]+|ai_boot_time_seconds) .*|ai_idle_busy\{reason="[a-z_]+"\} [01]|(ai_idle_[a-z_]+|ai_boot_time_seconds) [0-9]+)$' "$1" | grep -q .
}

tmp=$(mktemp "$DEST.XXXXXX") || exit 1
if ssh -o BatchMode=yes -o ConnectTimeout=5 "${HOST:-ai-server-direct}" "head -c $((MAX_BYTES + 1)) $SRC" > "$tmp" 2>/dev/null && valid "$tmp"; then
    chmod 0644 "$tmp"
    mv "$tmp" "$DEST"
else
    rm -f "$tmp" "$DEST"
fi
