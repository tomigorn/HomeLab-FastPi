#!/usr/bin/env bash
# Cloudflare DNS for the AI without Cloudflare in the path (spec docs/specs/ai-direct-https.md): ai and auth.holy-grail.ch as "DNS only" CNAMEs to the home DDNS name (HOME_DDNS) (No-IP follows the home IP; router WAN 443 -> Traefik :8443).
# Usage: ai-direct-dns.sh backup|apply|rollback|status
#   backup   saves the current ai/auth records (run first; apply refuses without it)
#   apply    ai -> CNAME $HOME_DDNS, proxied off; auth created the same way
#   rollback ai back to the saved record (tunnel CNAME, proxied); auth deleted
# Uses Traefik's DNS token (secrets/cf_dns_api_token, Zone DNS edit); it is never printed.
set -euo pipefail
ZONE_NAME=holy-grail.ch
TARGET=${HOME_DDNS:-$(sed -n 's/^HOME_DDNS=//p' /home/pi/Projects/Docker/DDNS/.env 2>/dev/null)}
[[ -n $TARGET ]] || { echo "HOME_DDNS unset (Docker/DDNS/.env)" >&2; exit 1; }
TOKEN_FILE=/home/pi/Projects/Docker/Traefik/traefik/secrets/cf_dns_api_token
BACKUP=/home/pi/.cache/claude-work/ai-direct/dns-backup.json
API=https://api.cloudflare.com/client/v4

cf() { # cf METHOD PATH [JSON]
  curl -sS -m 20 -X "$1" -H @<(printf 'Authorization: Bearer %s\nContent-Type: application/json\n' "$(sudo cat "$TOKEN_FILE")") ${3:+--data "$3"} "$API$2"
}
ok() { jq -e '.success' >/dev/null || { echo "Cloudflare API error" >&2; exit 1; }; }
ZONE=$(cf GET "/zones?name=$ZONE_NAME" | jq -r '.result[0].id')
[[ $ZONE =~ ^[0-9a-f]{32}$ ]] || { echo "zone not found" >&2; exit 1; }
record() { cf GET "/zones/$ZONE/dns_records?name=$1.$ZONE_NAME" | jq -c '.result[0] // empty'; }
show() { for h in ai auth; do echo "$h: $(record "$h" | jq -r '"\(.type) \(.content) proxied=\(.proxied)"' 2>/dev/null || true)"; done; echo "public: ai=$(dig +short ai.$ZONE_NAME @1.1.1.1 | tr '\n' ' ') auth=$(dig +short auth.$ZONE_NAME @1.1.1.1 | tr '\n' ' ')"; }

case "${1:-status}" in
  backup)
    mkdir -p "$(dirname "$BACKUP")"
    jq -n --argjson ai "$(r=$(record ai); echo "${r:-null}")" --argjson auth "$(r=$(record auth); echo "${r:-null}")" '{ai: $ai, auth: $auth}' > /home/pi/.cache/claude-work/ai-direct/dns-backup.json
    jq -e '.ai.id' "$BACKUP" >/dev/null && echo "saved $BACKUP ($(jq -r '.ai.type + " " + .ai.content + " proxied=" + (.ai.proxied|tostring)' "$BACKUP"))" ;;
  apply)
    jq -e '.ai.id' "$BACKUP" >/dev/null || { echo "run backup first" >&2; exit 1; }
    cf PATCH "/zones/$ZONE/dns_records/$(jq -r '.ai.id' "$BACKUP")" "$(jq -nc --arg t "$TARGET" '{type:"CNAME",content:$t,proxied:false,ttl:300}')" | ok
    if [[ -z $(record auth) ]]; then cf POST "/zones/$ZONE/dns_records" "$(jq -nc --arg t "$TARGET" '{type:"CNAME",name:"auth",content:$t,proxied:false,ttl:300}')" | ok; fi
    show ;;
  rollback)
    jq -e '.ai.id' "$BACKUP" >/dev/null || { echo "no backup at $BACKUP" >&2; exit 1; }
    cf PATCH "/zones/$ZONE/dns_records/$(jq -r '.ai.id' "$BACKUP")" "$(jq -c '.ai | {type, content, proxied, ttl}' "$BACKUP")" | ok
    a=$(record auth | jq -r '.id // empty'); [[ -n $a && $(jq -r '.auth.id // empty' "$BACKUP") == "" ]] && cf DELETE "/zones/$ZONE/dns_records/$a" | ok
    show ;;
  status) show ;;
  *) echo "usage: $0 backup|apply|rollback|status" >&2; exit 2 ;;
esac
