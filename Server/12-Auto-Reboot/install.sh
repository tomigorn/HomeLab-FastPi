#!/usr/bin/env bash
# Installs the automatic reboot (root copy of the script, timer) and the boot check. Idempotent.
# One-off window besides Sunday: install.sh --once 'YYYY-MM-DD HH:MM' (transient timer, gone after the next boot).
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
bash "$HERE/../../Docker/_global/install-root-scripts.sh"
sudo install -m 0644 "$HERE/fastpi-auto-reboot.service" "$HERE/fastpi-auto-reboot.timer" "$HERE/fastpi-boot-check.service" /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fastpi-auto-reboot.timer
sudo systemctl enable fastpi-boot-check.service
if [ "${1:-}" = --once ]; then
  sudo systemd-run --unit=fastpi-auto-reboot-once --description="fastpi automatic reboot, one-off window" \
    --on-calendar="${2:?usage: install.sh --once 'YYYY-MM-DD HH:MM'}:00 Europe/Zurich" --timer-property=Persistent=false \
    /bin/systemctl start fastpi-auto-reboot.service
fi
systemctl list-timers 'fastpi-auto-reboot*' --no-pager
