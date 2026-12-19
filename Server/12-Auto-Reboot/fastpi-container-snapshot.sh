#!/usr/bin/env bash
# Writes the names of the running containers with restart always/unless-stopped; fastpi-boot-check.sh starts the ones Docker did not bring back after a boot.
# Usage: fastpi-container-snapshot.sh   (at shutdown and every 5 min via fastpi-container-snapshot.service / -refresh.timer)
set -uo pipefail
FILE=${SNAP_FILE:-/home/pi/.local/state/fastpi-boot-check/running-containers}
DOCKER=${SNAP_DOCKER:-docker}
ids=$($DOCKER ps -q) || { echo "snapshot: docker ps failed, kept the old one" >&2; exit 1; }
list=""
if [ -n "$ids" ]; then
  # shellcheck disable=SC2086
  list=$($DOCKER inspect -f '{{.Name}} {{.HostConfig.RestartPolicy.Name}}' $ids) || { echo "snapshot: docker inspect failed, kept the old one" >&2; exit 1; }
fi
mkdir -p "$(dirname "$FILE")"
awk '$2 == "always" || $2 == "unless-stopped" { sub(/^\//, "", $1); print $1 }' <<<"$list" | sort > "$FILE.tmp" && mv "$FILE.tmp" "$FILE"
echo "snapshot: $(wc -l < "$FILE") containers"
