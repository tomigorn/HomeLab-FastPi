#!/usr/bin/env bash
# Copies tower's idle-shutdown verdict (what keeps it awake) into the node-exporter textfile dir; removes it when tower is down or sends nothing valid. Never wakes tower (tower-direct).
# Runs 2.5 min after each idle check (timer), so its short ssh never coincides with a check, which would count it as an SSH session.
# One bad line rejects the whole copy (removed): only tower_idle_* / tower_boot_time_seconds, no labels except reason.
set -u
DEST=${DEST:-/var/lib/node-exporter/textfile/tower_idle.prom}
SRC=/var/local/tower-idle.prom
MAX_BYTES=65536

valid() {
    [[ $(stat -c %s "$1") -le $MAX_BYTES ]] || return 1
    grep -q '^tower_idle_updated_timestamp_seconds [0-9]' "$1" || return 1
    ! grep -vE '^(# (HELP|TYPE) (tower_idle_[a-z_]+|tower_boot_time_seconds) .*|tower_idle_busy\{reason="[a-z_]+"\} [01]|(tower_idle_[a-z_]+|tower_boot_time_seconds) [0-9]+)$' "$1" | grep -q .
}

tmp=$(mktemp "$DEST.XXXXXX") || exit 1
if ssh -o BatchMode=yes -o ConnectTimeout=5 "${HOST:-tower-direct}" "head -c $((MAX_BYTES + 1)) $SRC" > "$tmp" 2>/dev/null && valid "$tmp"; then
    chmod 0644 "$tmp"
    mv "$tmp" "$DEST"
else
    rm -f "$tmp" "$DEST"
fi
