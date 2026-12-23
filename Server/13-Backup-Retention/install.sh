#!/usr/bin/env bash
# Installs the backup retention (root copy of the script, service, timer). Idempotent.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
bash "$HERE/../../Docker/_global/install-root-scripts.sh"
sudo install -m 0644 "$HERE/fastpi-backup-retention.service" "$HERE/fastpi-backup-retention.timer" /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fastpi-backup-retention.timer
systemctl list-timers 'fastpi-backup-retention*' --no-pager
