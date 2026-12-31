#!/usr/bin/env bash
# Installs the sshd drop-in and the routing sysctl of fastpi; reloads each only when its file changed. Idempotent.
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
echo "installed; check: sudo sshd -T | grep -i permitrootlogin; sysctl net.ipv4.ip_forward"
