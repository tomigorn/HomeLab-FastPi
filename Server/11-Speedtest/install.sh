#!/usr/bin/env bash
# Installs the Ookla speedtest CLI (official download, speedtest.net/apps/cli), the result folder and the nightly timer. Idempotent.
set -euo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
V=1.3.0
if ! command -v speedtest >/dev/null 2>&1 || ! speedtest --version 2>/dev/null | grep -q "$V"; then
  case "$(uname -m)" in
    aarch64|arm64) ARCH=aarch64 ;;
    x86_64|amd64)  ARCH=x86_64 ;;
    *) echo "unsupported arch $(uname -m)" >&2; exit 1 ;;
  esac
  tmp=$(mktemp -d)
  curl -fsSL -o "$tmp/st.tgz" "https://install.speedtest.net/app/cli/ookla-speedtest-${V}-linux-${ARCH}.tgz"
  tar xzf "$tmp/st.tgz" -C "$tmp" speedtest
  sudo install -m 0755 "$tmp/speedtest" /usr/local/bin/speedtest
  rm -rf "$tmp"
fi
speedtest --version | head -1
sudo install -d -o pi -g pi -m 0755 /var/lib/fastpi-speedtest
sudo install -m 0644 "$HERE/fastpi-speedtest.service" "$HERE/fastpi-speedtest.timer" /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable --now fastpi-speedtest.timer
systemctl list-timers fastpi-speedtest.timer --no-pager | head -2
