#!/usr/bin/env bash
# Quick Connect end to end through the public path (Cloudflare) with the SSO canary; spec docs/specs/navidrome-finamp.md.
# Grants the canary music-users for the run, and always strips and disables it afterwards. Uses one TOTP code and changes the canary's (unused) Navidrome password.
set -uo pipefail
AK=/home/pi/Projects/Docker/Authentik/scripts
cleanup() { bash "$AK/canary-disable.sh" >/dev/null 2>&1; bash "$AK/canary-groups.sh" list; }
trap cleanup EXIT
PUBLIC_IP=$(dig +short @1.1.1.1 music.holy-grail.ch | head -1)
[[ $PUBLIC_IP =~ ^[0-9.]+$ ]] || { echo "no public address for music.holy-grail.ch"; exit 1; }
bash "$AK/canary-groups.sh" add music-users >/dev/null
bash "$AK/canary-enable.sh" >/dev/null
PUBLIC_IP=$PUBLIC_IP python3 "$(dirname "$0")/quickconnect_e2e.py"
