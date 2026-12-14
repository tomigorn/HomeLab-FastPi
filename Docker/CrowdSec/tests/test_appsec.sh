#!/usr/bin/env bash
# Asks the AppSec endpoint directly (as the Traefik bouncer would) and checks the verdicts: worldwide access (no geo filter since 2026-12-14) and WAF rules for the direct SSO login (spec docs/specs/sso-direct.md).
# Usage: test_appsec.sh   (fastpi; afterwards removes any decision it caused for its test IPs)
set -uo pipefail
KEY=/home/pi/Projects/Docker/Traefik/traefik/secrets/crowdsec_lapi_key
HDR=/home/pi/.cache/claude-work/sso-direct/appsec-hdr
mkdir -p /home/pi/.cache/claude-work/sso-direct
( umask 077; printf 'X-Crowdsec-Appsec-Api-Key: %s\n' "$(cat "$KEY")" > /home/pi/.cache/claude-work/sso-direct/appsec-hdr )
fails=0
ask() { # ask IP HOST URI
  docker run --rm --user 1000 --network traefik_crowdsec -v "$HDR:/hdr:ro" curlimages/curl:latest -s -m 10 -o /dev/null -w '%{http_code}' \
    -H @/hdr -H "X-Crowdsec-Appsec-Ip: $1" -H "X-Crowdsec-Appsec-Host: $2" -H "X-Crowdsec-Appsec-Uri: $3" -H 'X-Crowdsec-Appsec-Verb: GET' -H 'X-Crowdsec-Appsec-User-Agent: appsec-test' http://10.24.11.2:7422/
}
check() { # check NAME WANT GOT
  if [[ $3 == "$2" ]]; then echo "ok   $1 ($3)"; else echo "FAIL $1 (want $2, got $3)"; fails=$((fails+1)); fi
}
check "CH ip, sso login page"      200 "$(ask 195.186.1.1 sso.holy-grail.ch /if/flow/default-authentication-flow/)"
check "DE ip, sso login page"      200 "$(ask 194.25.0.60 sso.holy-grail.ch /if/flow/default-authentication-flow/)"
check "US ip, sso login page"      200 "$(ask 3.3.3.3 sso.holy-grail.ch /if/flow/default-authentication-flow/)"
check "JP ip, sso login page"      200 "$(ask 210.130.0.1 sso.holy-grail.ch /if/flow/default-authentication-flow/)"
check "IN ip, sso login page"      200 "$(ask 49.44.0.1 sso.holy-grail.ch /if/flow/default-authentication-flow/)"
check "BR ip, sso login page"      200 "$(ask 200.160.2.3 sso.holy-grail.ch /if/flow/default-authentication-flow/)"
check "AU ip, sso login page"      200 "$(ask 1.128.0.1 sso.holy-grail.ch /if/flow/default-authentication-flow/)"
check "US ip, other host"          200 "$(ask 3.3.3.3 other.holy-grail.ch /)"
check "CH ip, .env probe (vpatch)" 403 "$(ask 195.186.1.1 sso.holy-grail.ch /.env)"
rm -f "$HDR"
for ip in 195.186.1.1 194.25.0.60 3.3.3.3 210.130.0.1 49.44.0.1 200.160.2.3 1.128.0.1; do docker exec crowdsec cscli decisions delete --ip "$ip" >/dev/null 2>&1; done
echo "$fails failed"
exit $((fails > 0))
