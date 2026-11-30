#!/usr/bin/env bash
# Install the OS update setup on fastpi (auto-updates.md "OS packages"). Idempotent; the replaced files are kept once a day in /var/backups/os-updates/.
# Usage: apt/install.sh             install
#        apt/install.sh --check     dry run of unattended-upgrades with the installed config (changes nothing)
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HERE/../../.." && pwd)

if [[ ${1:-} == --check ]]; then
  sudo unattended-upgrade --dry-run --debug 2>&1 | grep -E 'Allowed origins|Packages that will be upgraded|blacklist|Checking: (docker|containerd|tofu|lynis)|No packages found' || true
  exit 0
fi

backup() { [[ -e $1 && ! -e /var/backups/os-updates/$(date +%F)$1 ]] && sudo install -D -m 0644 "$1" "/var/backups/os-updates/$(date +%F)$1" || true; }

command -v needrestart >/dev/null || sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends needrestart
for f in /etc/apt/apt.conf.d/52unattended-upgrades-local /etc/apt/preferences.d/homelab-hold-majors.pref /etc/needrestart/conf.d/50-homelab.conf; do backup "$f"; done
sudo install -m 0644 "$HERE/52unattended-upgrades-local" /etc/apt/apt.conf.d/52unattended-upgrades-local
sudo install -m 0644 "$HERE/homelab-hold-majors.pref" /etc/apt/preferences.d/homelab-hold-majors.pref
sudo install -m 0644 "$HERE/needrestart-homelab.conf" /etc/needrestart/conf.d/50-homelab.conf
"$REPO/Docker/_global/install-root-scripts.sh"
sudo install -d -m 0755 /etc/systemd/system/apt-daily-upgrade.service.d
sudo install -m 0644 "$HERE/apt-daily-upgrade.service.d/os-update-report.conf" /etc/systemd/system/apt-daily-upgrade.service.d/os-update-report.conf
sudo systemctl daemon-reload
apt-config dump | grep -c 'Origins-Pattern::' | sed 's/^/origins: /'
echo "Next: $0 --check"
