#!/usr/bin/env bash
# Install the security monitoring units and the pre-commit hook on fastpi.
#
# Idempotent: safe to re-run after editing any of the files it copies.
set -euo pipefail

REPO=/home/pi/Projects
HERE="$REPO/Server/4-Security-Monitoring"

echo "==> state and metric directories"
sudo install -d -o pi -g pi -m 0755 /var/lib/security-scan
# node-exporter reads this directory; pi and the gid-65046 writers (clamav-scan) write to it (docs/container-hardening.md).
sudo install -d -o pi -g 65046 -m 2775 /var/lib/node-exporter/textfile
# beefy's transcode limits for the Activity container (beefy-idle-pull writes, Activity mounts it read-only)
sudo install -d -o pi -g pi -m 0755 /var/lib/beefy-transcode-limits
# Dependency-Track feed: own Trivy cache, API key (team fastpi-scanner, README "Dependency-Track") in secrets/
sudo install -d -o pi -g pi -m 0755 /var/lib/security-scan/trivy-cache-dt
sudo install -d -o pi -g pi -m 0700 /var/lib/security-scan/secrets
# LAN port inventory: baseline and scan results hold MACs and device names (private)
sudo install -d -o pi -g pi -m 0700 /var/lib/network-scan

echo "==> nmap (network-scan)"
command -v nmap >/dev/null 2>&1 || sudo apt-get install -y --no-install-recommends nmap

echo "==> gitleaks binary"
if ! command -v gitleaks >/dev/null 2>&1; then
    V=8.30.1
    case "$(uname -m)" in
        aarch64|arm64) ARCH=arm64 ;;
        x86_64|amd64)  ARCH=x64 ;;
        *) echo "unsupported arch $(uname -m)" >&2; exit 1 ;;
    esac
    tmp=$(mktemp -d)
    curl -fsSL -o "$tmp/gl.tar.gz" \
        "https://github.com/gitleaks/gitleaks/releases/download/v${V}/gitleaks_${V}_linux_${ARCH}.tar.gz"
    tar xzf "$tmp/gl.tar.gz" -C "$tmp" gitleaks
    sudo install -m 0755 "$tmp/gitleaks" /usr/local/bin/gitleaks
    rm -rf "$tmp"
fi
gitleaks version | sed 's/^/    gitleaks /'

echo "==> pre-commit hook (linked, so it stays version-controlled)"
# Never a repo-level core.hooksPath: it switches off the global hooks (names, user data, message rules), which run this link themselves.
git -C "$REPO" config --local --unset-all core.hooksPath || true
chmod +x "$REPO/.githooks/pre-commit"
ln -sfn ../../.githooks/pre-commit "$REPO/.git/hooks/pre-commit"
echo "    global hooks: $(git -C "$REPO" config core.hooksPath || echo none)"

echo "==> rkhunter, chkrootkit, Lynis (beefy: ssh beefy 'bash -s' < install-audit-tools.sh)"
"$HERE"/install-audit-tools.sh

echo "==> root-owned copy for security-access (root must not run pi-writable code)"
"$REPO"/Docker/_global/install-root-scripts.sh

echo "==> systemd units"
sudo install -m 0644 "$HERE"/security-scan.service "$HERE"/security-scan.timer \
                     "$HERE"/security-image-scan.service "$HERE"/security-image-scan.timer \
                     "$HERE"/security-av.service "$HERE"/security-av.timer \
                     "$HERE"/security-av-hits.service "$HERE"/security-av-hits.timer \
                     "$HERE"/security-audit.service "$HERE"/security-audit.timer \
                     "$HERE"/security-access.service "$HERE"/security-access.timer \
                     "$HERE"/security-code-scan.service "$HERE"/security-code-scan.timer \
                     "$HERE"/security-dt.service "$HERE"/security-dt.timer \
                     "$HERE"/beefy-idle-pull.service "$HERE"/beefy-idle-pull.timer \
                     "$HERE"/network-scan.service "$HERE"/network-scan.timer \
                     "$REPO"/Docker/_global/systemd/auto-update.service "$REPO"/Docker/_global/systemd/auto-update.timer \
                     /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now security-scan.timer security-image-scan.timer security-av.timer security-av-hits.timer security-audit.timer security-access.timer security-code-scan.timer security-dt.timer beefy-idle-pull.timer network-scan.timer auto-update.timer

echo "==> node-exporter must expose the textfile collector"
if ! docker inspect node-exporter --format '{{join .Args " "}}' 2>/dev/null | grep -q 'collector.textfile.directory'; then
    echo "    WARNING: node-exporter is not running with --collector.textfile.directory." >&2
    echo "    Run: cd $REPO/Docker/grafana && docker compose up -d node-exporter" >&2
fi

echo "==> first run (secrets + patches; images are weekly and slow)"
sudo systemctl start security-scan.service
systemctl --no-pager --lines=0 status security-scan.service | head -4 | sed 's/^/    /'

echo
echo "Done. Verify:"
echo "  systemctl list-timers 'security-*'"
echo "  docker exec prometheus wget -qO- http://node-exporter:9100/metrics | grep -E '^(security|clamav)_'"
echo "  python3 $HERE/test_security_scan.py"
echo "  bash $HERE/test_gitleaks_config.sh"
echo "  python3 $HERE/test_network_scan.py"
echo "  first port baseline: $HERE/network_scan.py scan && $HERE/network_scan.py accept --all"
