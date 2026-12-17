#!/usr/bin/env bash
# Cloudflare DNS for the SSO without Cloudflare in the path (spec docs/specs/sso-direct.md): sso.holy-grail.ch as a "DNS only" CNAME to the home DDNS name (HOME_DDNS) (No-IP follows the home IP; router WAN 443 -> Traefik :8443).
# Usage: sso-direct-dns.sh backup|apply|rollback|delete-auth|status
#   backup      saves the current sso and auth records (run first; apply and delete-auth refuse without it)
#   apply       sso -> CNAME $HOME_DDNS, proxied off, TTL 300
#   rollback    sso back to the saved record (tunnel CNAME, proxied); auth re-created from the backup if it was deleted
#   delete-auth deletes auth.holy-grail.ch (retired with the AI's own outpost)
# Uses Traefik's DNS token (secrets/cf_dns_api_token, Zone DNS edit); it is never printed.
set -euo pipefail
ZONE_NAME=holy-grail.ch
TARGET=${HOME_DDNS:-$(sed -n 's/^HOME_DDNS=//p' /home/pi/Projects/Docker/DDNS/.env 2>/dev/null)}
[[ -n $TARGET ]] || { echo "HOME_DDNS unset (Docker/DDNS/.env)" >&2; exit 1; }
TOKEN_FILE=/home/pi/Projects/Docker/Traefik/traefik/secrets/cf_dns_api_token
BACKUP=/home/pi/.cache/claude-work/sso-direct/dns-backup.json
API=https://api.cloudflare.com/client/v4

cf() { # cf METHOD PATH [JSON]
  curl -sS -m 20 -X "$1" -H @<(printf 'Authorization: Bearer %s\nContent-Type: application/json\n' "$(sudo cat "$TOKEN_FILE")") ${3:+--data "$3"} "$API$2"
}
ok() { jq -e '.success' >/dev/null || { echo "Cloudflare API error" >&2; exit 1; }; }
ZONE=$(cf GET "/zones?name=$ZONE_NAME" | jq -r '.result[0].id')
[[ $ZONE =~ ^[0-9a-f]{32}$ ]] || { echo "zone not found" >&2; exit 1; }
record() { cf GET "/zones/$ZONE/dns_records?name=$1.$ZONE_NAME" | jq -c '.result[0] // empty'; }
show() {
  for h in sso auth; do echo "$h: $(record "$h" | jq -r '"\(.type) \(.content) proxied=\(.proxied) ttl=\(.ttl)"' 2>/dev/null || true)"; done
  echo "public: sso=$(dig +short sso.$ZONE_NAME @1.1.1.1 | tr '\n' ' ') auth=$(dig +short auth.$ZONE_NAME @1.1.1.1 | tr '\n' ' ')"
}

case "${1:-status}" in
  backup)
    mkdir -p /home/pi/.cache/claude-work/sso-direct
    jq -n --argjson sso "$(r=$(record sso); echo "${r:-null}")" --argjson auth "$(r=$(record auth); echo "${r:-null}")" '{sso: $sso, auth: $auth}' > /home/pi/.cache/claude-work/sso-direct/dns-backup.json
    jq -e '.sso.id' "$BACKUP" >/dev/null && echo "saved $BACKUP ($(jq -r '.sso.type + " " + .sso.content + " proxied=" + (.sso.proxied|tostring)' "$BACKUP"); auth: $(jq -r '.auth.content // "none"' "$BACKUP"))" ;;
  apply)
    jq -e '.sso.id' "$BACKUP" >/dev/null || { echo "run backup first" >&2; exit 1; }
    cf PATCH "/zones/$ZONE/dns_records/$(jq -r '.sso.id' "$BACKUP")" "$(jq -nc --arg t "$TARGET" '{type:"CNAME",content:$t,proxied:false,ttl:300}')" | ok
    show ;;
  rollback)
    jq -e '.sso.id' "$BACKUP" >/dev/null || { echo "no backup at $BACKUP" >&2; exit 1; }
    cf PATCH "/zones/$ZONE/dns_records/$(jq -r '.sso.id' "$BACKUP")" "$(jq -c '.sso | {type, content, proxied, ttl}' "$BACKUP")" | ok
    if jq -e '.auth.id' "$BACKUP" >/dev/null && [[ -z $(record auth) ]]; then cf POST "/zones/$ZONE/dns_records" "$(jq -c '.auth | {type, name: "auth", content, proxied, ttl}' "$BACKUP")" | ok; fi
    show ;;
  delete-auth)
    jq -e '.auth.id' "$BACKUP" >/dev/null || { echo "no auth record in the backup, run backup first" >&2; exit 1; }
    a=$(record auth | jq -r '.id // empty'); [[ -n $a ]] && cf DELETE "/zones/$ZONE/dns_records/$a" | ok
    show ;;
  status) show ;;
  *) echo "usage: $0 backup|apply|rollback|delete-auth|status" >&2; exit 2 ;;
esac
[[ ${1:-status} == apply ]] && echo "next: dig +short sso.$ZONE_NAME @1.1.1.1; curl -sI https://sso.$ZONE_NAME/ | grep -i cf-ray (empty)"
exit 0
