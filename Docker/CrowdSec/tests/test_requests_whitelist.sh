#!/usr/bin/env bash
# Runs the CrowdSec parsers on sample Traefik lines: signed-in traffic on routers behind Authentik (passed forward auth, or cancelled 499) is whitelisted, everything else is not. Uses the live crowdsec container, or a throwaway one with the repo's parser (CI).
set -uo pipefail
fail=0
HERE=$(cd "$(dirname "$0")" && pwd)
CS_CONTAINER=${CS_CONTAINER:-crowdsec}
if [[ $(docker inspect -f '{{.State.Running}}' "$CS_CONTAINER" 2>/dev/null) != true ]]; then
  tag=$(sed -n 's/^CROWDSEC_TAG=//p' "$HERE/../.env.example")
  CS_CONTAINER=crowdsec-whitelist-test-$$
  trap 'docker kill "$CS_CONTAINER" >/dev/null 2>&1' EXIT
  docker run -d --rm --name "$CS_CONTAINER" -e COLLECTIONS=crowdsecurity/traefik -e DISABLE_ONLINE_API=true -e CROWDSEC_BYPASS_DB_VOLUME_CHECK=true \
    -v "$HERE/../config/parsers/requests-signed-in.yaml:/etc/crowdsec/parsers/s02-enrich/requests-signed-in.yaml:ro" \
    "crowdsecurity/crowdsec:$tag" >/dev/null || { echo "FAIL could not start the throwaway crowdsec"; exit 1; }
  for _ in $(seq 120); do
    docker exec "$CS_CONTAINER" cscli parsers list 2>/dev/null | grep -q 'crowdsecurity/traefik-logs' && break
    sleep 2
  done
fi
explain() { docker exec "$CS_CONTAINER" cscli explain --type traefik --log "$1" 2>&1; }
expect() {
  local want=$1 name=$2 line=$3 out got
  out=$(explain "$line")
  if grep -Eq 'local/requests-signed-in' <<<"$out" && grep -q 'whitelisted' <<<"$out"; then got=whitelisted; else got=counted; fi
  if [[ $got == "$want" ]]; then echo "PASS $name"; else echo "FAIL $name: $got, want $want"; fail=1; fi
}
ip=203.0.113.7
ts='31/Oct/2026:10:51:38 +0000'
expect whitelisted "seerr api reached the backend" \
  "$ip - - [$ts] \"GET /api/v1/request/42 HTTP/2.0\" 200 900 \"-\" \"-\" 1 \"requests@file\" \"http://192.168.1.102:5055\" 12ms"
expect whitelisted "download-now 403 from the backend" \
  "$ip - - [$ts] \"GET /_download-now/api?type=movie&tmdb=1 HTTP/2.0\" 403 52 \"-\" \"-\" 2 \"requests@file\" \"http://192.168.1.102:5055\" 90ms"
expect counted "seerr answered by a middleware (no session, ban, wake gate)" \
  "$ip - - [$ts] \"GET /api/v1/request/42 HTTP/2.0\" 403 9 \"-\" \"-\" 3 \"requests@file\" \"-\" 0ms"
expect counted "other router" \
  "$ip - - [$ts] \"GET /api/v1/request/42 HTTP/2.0\" 200 900 \"-\" \"-\" 4 \"audiobookshelf@file\" \"http://audiobookshelf:8080\" 12ms"
expect whitelisted "tech stack prefetch reached the backend" \
  "$ip - - [$ts] \"GET /_next/data/abc/devops/grafana.json?quadrant=devops&id=grafana HTTP/1.1\" 200 31 \"-\" \"-\" 5 \"tech-radar@file\" \"http://tech-radar:80\" 621ms"
expect counted "tech stack answered by a middleware" \
  "$ip - - [$ts] \"GET /login HTTP/1.1\" 302 0 \"-\" \"-\" 6 \"tech-radar@file\" \"-\" 0ms"
expect whitelisted "tech stack prefetch cancelled by the browser (499, no backend)" \
  "$ip - - [$ts] \"GET /_next/data/abc/devops/grafana.json?quadrant=devops&id=grafana HTTP/1.1\" 499 0 \"-\" \"-\" 7 \"tech-radar@file\" \"-\" 320ms"
expect whitelisted "tech stack static asset reached the backend" \
  "$ip - - [$ts] \"GET /_next/static/chunks/main.js HTTP/2.0\" 200 900 \"-\" \"-\" 8 \"tech-radar@file\" \"http://tech-radar:80\" 3ms"
expect counted "tech stack static asset 404 without backend (not signed in)" \
  "$ip - - [$ts] \"GET /_next/static/chunks/main.js HTTP/2.0\" 404 0 \"-\" \"-\" 19 \"tech-radar@file\" \"-\" 3ms"
expect counted "tech stack other path" \
  "$ip - - [$ts] \"GET /wp-login.php HTTP/1.1\" 404 0 \"-\" \"-\" 9 \"tech-radar@file\" \"-\" 3ms"
expect counted "tech stack POST to _next" \
  "$ip - - [$ts] \"POST /_next/data/x.json HTTP/1.1\" 404 0 \"-\" \"-\" 10 \"tech-radar@file\" \"-\" 3ms"
expect counted "_next path on another host" \
  "$ip - - [$ts] \"GET /_next/data/abc/x.json HTTP/1.1\" 404 0 \"-\" \"-\" 11 \"jellyfin@file\" \"-\" 3ms"
expect whitelisted "any sso router: passed forward auth (backend set)" \
  "$ip - - [$ts] \"GET /api/pages/1 HTTP/2.0\" 200 900 \"-\" \"-\" 12 \"wiki@file\" \"http://wiki:3000\" 12ms"
expect whitelisted "sso router: cancelled by the browser (499, no backend)" \
  "$ip - - [$ts] \"GET /api/pages/1 HTTP/2.0\" 499 0 \"-\" \"-\" 13 \"wiki@file\" \"-\" 40ms"
expect counted "sso router: 302 to the sign-in page" \
  "$ip - - [$ts] \"GET /api/pages/1 HTTP/2.0\" 302 0 \"-\" \"-\" 14 \"wiki@file\" \"-\" 1ms"
expect counted "sso router: 403 from forward auth" \
  "$ip - - [$ts] \"GET /api/pages/1 HTTP/2.0\" 403 9 \"-\" \"-\" 15 \"wiki@file\" \"-\" 1ms"
expect counted "sso router: 404 without backend" \
  "$ip - - [$ts] \"GET /wp-login.php HTTP/2.0\" 404 9 \"-\" \"-\" 16 \"wiki@file\" \"-\" 1ms"
expect counted "router without sso: backend set" \
  "$ip - - [$ts] \"GET /pages/p HTTP/2.0\" 200 9 \"-\" \"-\" 17 \"sso-direct@file\" \"http://authentik:9000\" 1ms"
expect counted "router without sso: 499" \
  "$ip - - [$ts] \"GET /pages/p HTTP/2.0\" 499 0 \"-\" \"-\" 18 \"sso-direct@file\" \"-\" 1ms"
expect whitelisted "jellyfin: item answered 2xx by jellyfin (valid token)" \
  "$ip - - [$ts] \"GET /Items/fedcba9876543210fedcba9876543210?UserId=0123456789abcdef0123456789abcdef&Fields=Chapters HTTP/2.0\" 200 900 \"-\" \"-\" 20 \"jellyfin@file\" \"http://192.168.1.102:8096\" 12ms"
expect whitelisted "jellyfin stream router: 206 from jellyfin" \
  "$ip - - [$ts] \"GET /Videos/fedcba9876543210fedcba9876543210/stream HTTP/2.0\" 206 900 \"-\" \"-\" 21 \"jellyfin-stream@file\" \"http://192.168.1.102:8096\" 12ms"
expect counted "jellyfin: 401 from jellyfin (no token)" \
  "$ip - - [$ts] \"GET /Items/fedcba9876543210fedcba9876543210 HTTP/2.0\" 401 0 \"-\" \"-\" 22 \"jellyfin@file\" \"http://192.168.1.102:8096\" 2ms"
expect counted "jellyfin: 404 from jellyfin" \
  "$ip - - [$ts] \"GET /wp-login.php HTTP/2.0\" 404 0 \"-\" \"-\" 23 \"jellyfin@file\" \"http://192.168.1.102:8096\" 2ms"
expect counted "jellyfin: 403 from a middleware (ban, gate)" \
  "$ip - - [$ts] \"GET /Items/fedcba9876543210fedcba9876543210 HTTP/2.0\" 403 0 \"-\" \"-\" 24 \"jellyfin@file\" \"-\" 0ms"
expect counted "jellyfin: public info is 200 without login" \
  "$ip - - [$ts] \"GET /System/Info/Public HTTP/2.0\" 200 300 \"-\" \"-\" 25 \"jellyfin@file\" \"http://192.168.1.102:8096\" 2ms"
expect counted "jellyfin: images are 200 without login" \
  "$ip - - [$ts] \"GET /Items/fedcba9876543210fedcba9876543210/Images/Primary?quality=90 HTTP/2.0\" 200 9000 \"-\" \"-\" 26 \"jellyfin@file\" \"http://192.168.1.102:8096\" 2ms"
expect counted "jellyfin: web client is 200 without login" \
  "$ip - - [$ts] \"GET /web/index.html HTTP/2.0\" 200 9000 \"-\" \"-\" 27 \"jellyfin@file\" \"http://192.168.1.102:8096\" 2ms"
expect counted "jellyfin: public users list" \
  "$ip - - [$ts] \"GET /Users/Public HTTP/2.0\" 200 2 \"-\" \"-\" 28 \"jellyfin@file\" \"http://192.168.1.102:8096\" 2ms"
expect counted "music jellyfin is not covered" \
  "$ip - - [$ts] \"GET /Items/fedcba9876543210fedcba9876543210 HTTP/2.0\" 200 900 \"-\" \"-\" 29 \"music-jellyfin@file\" \"http://192.168.1.102:8096\" 2ms"
# burst: 150 lines from one IP must (not) reach http-crawl-non_statics; kind signed = alternating 200 with backend and 499 without, sso = 302 without backend, probe = 404 without backend
burst() {
  local router=$1 path=$2 kind=$3 f=/tmp/burst-$$.log i
  : >"$f"
  for i in $(seq 150); do
    case $kind in
      signed) if ((i % 3)); then echo "2001:db8::336 - - [$ts] \"GET $path$i.json?q=$i HTTP/1.1\" 200 31 \"-\" \"-\" $i \"$router\" \"http://backend:80\" 3ms"; else echo "2001:db8::336 - - [$ts] \"GET $path$i.json?q=$i HTTP/1.1\" 499 0 \"-\" \"-\" $i \"$router\" \"-\" 3ms"; fi ;;
      sso) echo "2001:db8::337 - - [$ts] \"GET $path$i HTTP/2.0\" 302 0 \"-\" \"-\" $i \"$router\" \"-\" 1ms" ;;
      jf) echo "2001:db8::339 - - [$ts] \"GET $path$i?UserId=0123456789abcdef0123456789abcdef HTTP/2.0\" 200 900 \"-\" \"-\" $i \"$router\" \"http://192.168.1.102:8096\" 30ms" ;;
      jf401) echo "2001:db8::340 - - [$ts] \"GET $path$i HTTP/2.0\" 401 0 \"-\" \"-\" $i \"$router\" \"http://192.168.1.102:8096\" 2ms" ;;
      probe) echo "2001:db8::338 - - [$ts] \"GET $path$i HTTP/2.0\" 404 0 \"-\" \"-\" $i \"$router\" \"-\" 1ms" ;;
    esac >>"$f"
  done
  docker cp "$f" "$CS_CONTAINER:$f" >/dev/null && docker exec "$CS_CONTAINER" cscli explain --type traefik --file "$f" 2>&1 | grep -c "Scenarios\|http-crawl-non_statics"
  docker exec "$CS_CONTAINER" rm -f "$f" >/dev/null 2>&1; rm -f "$f"
}
n=$(burst tech-radar@file /_next/data/abc/devops/x signed)
if [[ $n == 0 ]]; then echo "PASS 150 signed-in tech stack lines incl. 499: no scenario fed"; else echo "FAIL 150 signed-in tech stack lines fed the scenario ($n)"; fail=1; fi
n=$(burst wiki@file /api/pages/ signed)
if [[ $n == 0 ]]; then echo "PASS 150 signed-in wiki lines incl. 499: no scenario fed"; else echo "FAIL 150 signed-in wiki lines fed the scenario ($n)"; fail=1; fi
n=$(burst wiki@file /pages/p sso)
if [[ $n != 0 ]]; then echo "PASS 150 unauthenticated 302s: still feed the crawl scenario"; else echo "FAIL 150 unauthenticated 302s did not feed the scenario"; fail=1; fi
n=$(burst other@file /pages/p sso)
if [[ $n != 0 ]]; then echo "PASS 150 page requests elsewhere: still feed the scenario"; else echo "FAIL 150 page requests did not feed the scenario"; fail=1; fi
n=$(burst wiki@file /probe/ probe)
if [[ $n != 0 ]]; then echo "PASS 150 unauthenticated 404s: still counted (probing)"; else echo "FAIL 150 unauthenticated 404s not counted"; fail=1; fi
n=$(burst jellyfin@file /Items/fedcba9876543210fedcba98765432 jf)
if [[ $n == 0 ]]; then echo "PASS 150 signed-in jellyfin item fetches (app start): no scenario fed"; else echo "FAIL 150 signed-in jellyfin item fetches fed the scenario ($n)"; fail=1; fi
n=$(burst jellyfin@file /Items/fedcba9876543210fedcba98765432 jf401)
if [[ $n != 0 ]]; then echo "PASS 150 jellyfin 401s (no token): still counted"; else echo "FAIL 150 jellyfin 401s not counted"; fail=1; fi
# the router list in the parser must equal the routers with authentik / authentik-basic in the Traefik dynamic files
want=$(python3 -I "$HERE/sso_routers.py" "$HERE/../../Traefik/traefik/dynamic" 2>&1)
have=$(python3 -I - "$HERE/../config/parsers/requests-signed-in.yaml" <<'PY'
import sys,re
t=open(sys.argv[1]).read()
m=re.search(r"router_name in \[([^\]]*)\]",t)
print(" ".join(sorted(x.strip().strip("'").removesuffix("@file") for x in m.group(1).split(","))))
PY
)
if [[ $want == "$have" ]]; then echo "PASS parser router list matches the Traefik configs"; else echo "FAIL parser router list differs from Traefik: want [$want] have [$have]"; fail=1; fi
exit $fail
