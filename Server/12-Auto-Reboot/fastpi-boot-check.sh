#!/usr/bin/env bash
# After an automatic reboot (fastpi-auto-reboot): waits for the containers to settle, runs the edge checks and sends a Telegram summary. Other boots: does nothing.
# Usage: fastpi-boot-check.sh   (runs at every boot via fastpi-boot-check.service)
set -uo pipefail
G=/home/pi/Projects/Docker/_global/scripts
AR_STATE=${BC_AR_STATE:-/var/lib/fastpi-auto-reboot}
STATE=${BC_STATE:-/home/pi/.local/state/fastpi-boot-check}
PROM=${BC_PROM:-/var/lib/node-exporter/textfile/fastpi_boot_check.prom}
NOTIFY=${BC_NOTIFY:-$G/notify.sh}
SETTLE_MIN=${BC_SETTLE_MIN:-120}
SETTLE_MAX=${BC_SETTLE_MAX:-600}
NOW=${BC_NOW:-$(date +%s)}

BOOT_ID=${BC_BOOT_ID:-$(cat /proc/sys/kernel/random/boot_id)}
BOOT_TIME=${BC_BOOT_TIME:-$(awk '/^btime/ {print $2}' /proc/stat)}
# last-reboot = "<epoch> <boot id>" written just before systemctl reboot: act only on a different boot that started within 30 min of it
read -r reboot_at marker_boot < "$AR_STATE/last-reboot" 2>/dev/null
if ! [[ ${reboot_at:-} =~ ^[0-9]+$ && -n ${marker_boot:-} && $BOOT_TIME =~ ^[0-9]+$ ]] || [ "$marker_boot" = "$BOOT_ID" ] \
  || [ $((BOOT_TIME - reboot_at)) -lt 0 ] || [ $((BOOT_TIME - reboot_at)) -gt 1800 ] || [ "$reboot_at" = "$(cat "$STATE/checked" 2>/dev/null)" ]; then
  echo "boot-check: not right after an automatic reboot, nothing to do"; exit 0
fi

check() { # check <kind> [arg]
  [ -n "${BC_CHECK:-}" ] && { "$BC_CHECK" "$@"; return; }
  case "$1" in
    post-update) bash "$G/post-update-check.sh" "$2" | tail -3 ;;
    canary) bash /home/pi/Projects/Docker/Authentik/scripts/canary-verify.sh | grep -E 'SSO_VERIFY|LOGIN_' ;;
    dns) r=$(dig +short +time=3 +tries=2 @192.168.1.2 sso.holy-grail.ch | head -1); echo "sso.holy-grail.ch from the LAN: ${r:-none}"; [ "$r" = 192.168.1.2 ] ;;
    public) c=$(curl -s -m 20 -o /dev/null -w '%{http_code}' --doh-url https://1.1.1.1/dns-query https://home.holy-grail.ch/); echo "home.holy-grail.ch via Cloudflare: $c"; [ "$c" = 200 ] ;;
  esac
}

settled() { [ -z "$(docker ps -q --filter health=starting; docker ps -aq --filter status=restarting --filter status=created)" ] && docker inspect -f '{{.State.Running}}' traefik 2>/dev/null | grep -q true; }
sleep "$SETTLE_MIN"
waited=$SETTLE_MIN
while [ "$waited" -lt "$SETTLE_MAX" ] && ! settled; do sleep 15; waited=$((waited + 15)); done
echo "boot-check: settled after ${waited}s, checking"

failed=()
for p in Traefik Authentik CrowdSec adguard cloudflared; do
  echo "== post-update $p"; check post-update "$p" || failed+=("post-update $p")
done
for k in canary dns public; do echo "== $k"; check "$k" || failed+=("$k"); done

mkdir -p "$STATE" "$(dirname "$PROM")"
echo "$reboot_at" > "$STATE/checked"
ok=1; [ ${#failed[@]} -gt 0 ] && ok=0
printf '%s\n' "# HELP fastpi_boot_check_ok Edge checks after the last automatic reboot: 1 all passed, 0 something failed." \
  "fastpi_boot_check_ok $ok" "fastpi_boot_check_failed_checks ${#failed[@]}" "fastpi_boot_check_timestamp_seconds $NOW" > "$PROM.tmp" && mv "$PROM.tmp" "$PROM"
boot=$(uptime -p 2>/dev/null)
if [ "$ok" = 1 ]; then
  $NOTIFY action "✅ <b>fastpi boot check OK</b>

• automatic reboot done, $boot
• edge post-update checks, SSO canary login, LAN DNS, public path: all passed"
  echo "boot-check: all passed"; exit 0
fi
list=$(printf '%s, ' "${failed[@]}"); list=${list%, }
$NOTIFY action "❌ <b>fastpi boot check FAILED</b>

• failed: $list
• log: journalctl -u fastpi-boot-check; then Docker/_global/scripts/smoke-test.sh"
echo "boot-check: FAILED: $list"; exit 1
