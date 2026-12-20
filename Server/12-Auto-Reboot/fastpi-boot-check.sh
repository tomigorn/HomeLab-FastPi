#!/usr/bin/env bash
# Every boot: 10 min after boot starts the containers from the shutdown snapshot that Docker did not bring back, Telegram when it had to. After an automatic reboot (fastpi-auto-reboot) also: waits for the containers to settle, runs the edge checks and sends a Telegram summary.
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
DOCKER=${BC_DOCKER:-docker}
SNAPSHOT=${BC_SNAPSHOT:-$STATE/running-containers}
RESTORE_AFTER=${BC_RESTORE_AFTER:-600}
RECHECK=${BC_RECHECK:-30}
snap_ok=0; snap=$(cat "$SNAPSHOT" 2>/dev/null) && snap_ok=1

BOOT_ID=${BC_BOOT_ID:-$(cat /proc/sys/kernel/random/boot_id)}
BOOT_TIME=${BC_BOOT_TIME:-$(awk '/^btime/ {print $2}' /proc/stat)}
# last-reboot = "<epoch> <boot id>" written just before systemctl reboot: act only on a different boot that started within 30 min of it
read -r reboot_at marker_boot 2>/dev/null < "$AR_STATE/last-reboot"
auto=1
if ! [[ ${reboot_at:-} =~ ^[0-9]+$ && -n ${marker_boot:-} && $BOOT_TIME =~ ^[0-9]+$ ]] || [ "$marker_boot" = "$BOOT_ID" ] \
  || [ $((BOOT_TIME - reboot_at)) -lt 0 ] || [ $((BOOT_TIME - reboot_at)) -gt 1800 ] || [ "$reboot_at" = "$(cat "$STATE/checked" 2>/dev/null)" ]; then
  auto=0
fi

# docker kill -s once flagged containers as stopped by hand, so dockerd skipped them at boot (2026-12-17)
wait_s=$((BOOT_TIME + RESTORE_AFTER - NOW)); [ "$wait_s" -gt 0 ] && sleep "$wait_s"
restore_ok=1
if [ "$snap_ok" = 0 ]; then
  restore_ok=0
  echo "boot-check: no container snapshot ($SNAPSHOT)"
  $NOTIFY action "⚠️ <b>fastpi boot: no container snapshot</b>

• cannot check that every container came back ($SNAPSHOT missing)
• check: docker ps -a --filter status=exited; systemctl status fastpi-container-snapshot-refresh.timer"
else
  running=$($DOCKER ps --format '{{.Names}}')
  started=(); down=()
  for c in $snap; do
    grep -qxF "$c" <<<"$running" && continue
    echo "boot-check: $c did not come back, starting it"
    $DOCKER start "$c" >/dev/null 2>&1
  done
  [ "$RECHECK" -gt 0 ] && sleep "$RECHECK"
  now_running=$($DOCKER ps --format '{{.Names}}')
  for c in $snap; do
    grep -qxF "$c" <<<"$running" && continue
    if grep -qxF "$c" <<<"$now_running"; then started+=("$c"); else down+=("$c"); fi
  done
  if [ ${#started[@]} -gt 0 ] || [ ${#down[@]} -gt 0 ]; then
    [ ${#down[@]} -gt 0 ] && restore_ok=0
    msg="⚠️ <b>fastpi boot: containers Docker did not start</b>
"
    [ ${#started[@]} -gt 0 ] && { l=$(printf '%s, ' "${started[@]}"); msg+="
• started by the boot check: ${l%, }"; }
    [ ${#down[@]} -gt 0 ] && { l=$(printf '%s, ' "${down[@]}"); msg+="
• still down: ${l%, }"; }
    msg+="
• why: docker ps -a --filter status=exited; journalctl -u docker -b"
    $NOTIFY action "$msg"
    echo "boot-check: started ${started[*]:-none}, still down ${down[*]:-none}"
  else
    echo "boot-check: all $(wc -w <<<"$snap") snapshot containers came back"
  fi
fi
if [ "$auto" = 0 ]; then
  echo "boot-check: not right after an automatic reboot, no edge checks"; [ "$restore_ok" = 1 ]; exit
fi

check() { # check <kind> [arg]
  [ -n "${BC_CHECK:-}" ] && { "$BC_CHECK" "$@"; return; }
  case "$1" in
    post-update) bash "$G/post-update-check.sh" "$2" | tail -3 ;;
    canary) bash /home/pi/Projects/Docker/Authentik/scripts/canary-verify.sh | grep -E 'SSO_VERIFY|LOGIN_' ;;
    dns) r=$(dig +short +time=3 +tries=2 @192.168.1.2 sso.holy-grail.ch | head -1); echo "sso.holy-grail.ch from the LAN: ${r:-none}"; [ "$r" = 192.168.1.2 ] ;;
    public) t=$(curl -s -m 20 -o /dev/null -w '%{http_code} %{redirect_url}' --doh-url https://1.1.1.1/dns-query https://wiki.holy-grail.ch/); d=$(curl -s -m 20 -o /dev/null -w '%{http_code}' --doh-url https://1.1.1.1/dns-query https://sso.holy-grail.ch/if/flow/default-authentication-flow/)
      echo "wiki via the Cloudflare tunnel: ${t%% *}; sso login direct: $d"; [[ $t == "302 https://sso.holy-grail.ch/application/o/authorize/"* && $d == 200 ]] ;;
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
