#!/usr/bin/env bash
# Installs the sshd drop-in, the routing sysctl and the 14 s watchdog of fastpi; reloads each only when its file changed. Idempotent.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
if ! cmp -s "$HERE/sshd-10-hardening.conf" /etc/ssh/sshd_config.d/10-hardening.conf; then
  sudo install -o root -g root -m 0644 "$HERE/sshd-10-hardening.conf" /etc/ssh/sshd_config.d/10-hardening.conf
  sudo sshd -t && sudo systemctl reload ssh
fi
if ! cmp -s "$HERE/80-forwarding.conf" /etc/sysctl.d/80-forwarding.conf; then
  sudo install -o root -g root -m 0644 "$HERE/80-forwarding.conf" /etc/sysctl.d/80-forwarding.conf
  sudo sysctl --system >/dev/null
fi
if ! cmp -s "$HERE/50-watchdog.conf" /etc/systemd/system.conf.d/50-watchdog.conf || [[ -e /etc/systemd/system.conf.d/10-watchdog.conf ]]; then
  sudo install -o root -g root -m 0644 "$HERE/50-watchdog.conf" /etc/systemd/system.conf.d/50-watchdog.conf
  sudo rm -f /etc/systemd/system.conf.d/10-watchdog.conf
  sudo systemctl daemon-reexec
fi
echo "installed; check: systemctl show -p RuntimeWatchdogUSec; sudo sshd -T | grep -i permitrootlogin; sysctl net.ipv4.ip_forward"
