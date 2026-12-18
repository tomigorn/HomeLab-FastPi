#!/usr/bin/env bash
# Runs the CrowdSec parsers on sample Traefik lines: signed-in Seerr and Tech Stack traffic is whitelisted, everything else is not. Uses the live crowdsec container, or a throwaway one with the repo's parser (CI).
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
    -v "$HERE/../config/parsers/tech-radar-prefetch.yaml:/etc/crowdsec/parsers/s02-enrich/tech-radar-prefetch.yaml:ro" \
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
  if grep -Eq 'local/(requests-signed-in|tech-radar-prefetch)' <<<"$out" && grep -q 'whitelisted' <<<"$out"; then got=whitelisted; else got=counted; fi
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
  "$ip - - [$ts] \"GET /api/v1/request/42 HTTP/2.0\" 200 900 \"-\" \"-\" 4 \"jellyfin@file\" \"http://192.168.1.102:8096\" 12ms"
expect whitelisted "tech stack prefetch reached the backend" \
  "$ip - - [$ts] \"GET /_next/data/abc/devops/grafana.json?quadrant=devops&id=grafana HTTP/1.1\" 200 31 \"-\" \"-\" 5 \"tech-radar@file\" \"http://tech-radar:80\" 621ms"
expect counted "tech stack answered by a middleware" \
  "$ip - - [$ts] \"GET /login HTTP/1.1\" 302 0 \"-\" \"-\" 6 \"tech-radar@file\" \"-\" 0ms"
expect whitelisted "tech stack prefetch cancelled by the browser (499, no backend)" \
  "$ip - - [$ts] \"GET /_next/data/abc/devops/grafana.json?quadrant=devops&id=grafana HTTP/1.1\" 499 0 \"-\" \"-\" 7 \"tech-radar@file\" \"-\" 320ms"
expect whitelisted "tech stack static asset" \
  "$ip - - [$ts] \"GET /_next/static/chunks/main.js HTTP/2.0\" 404 0 \"-\" \"-\" 8 \"tech-radar@file\" \"-\" 3ms"
expect counted "tech stack other path" \
  "$ip - - [$ts] \"GET /wp-login.php HTTP/1.1\" 404 0 \"-\" \"-\" 9 \"tech-radar@file\" \"-\" 3ms"
expect counted "tech stack POST to _next" \
  "$ip - - [$ts] \"POST /_next/data/x.json HTTP/1.1\" 404 0 \"-\" \"-\" 10 \"tech-radar@file\" \"-\" 3ms"
expect counted "_next path on another host" \
  "$ip - - [$ts] \"GET /_next/data/abc/x.json HTTP/1.1\" 404 0 \"-\" \"-\" 11 \"jellyfin@file\" \"-\" 3ms"
# burst: 120 lines from one IP must (not) reach http-crawl-non_statics
burst() {
  local router=$1 path=$2 f=/tmp/burst-$$.log i
  : >"$f"
  for i in $(seq 120); do echo "2001:db8::336 - - [$ts] \"GET $path$i.json?q=$i HTTP/1.1\" 499 0 \"-\" \"-\" $i \"$router\" \"-\" 3ms" >>"$f"; done
  docker cp "$f" "$CS_CONTAINER:$f" >/dev/null && docker exec "$CS_CONTAINER" cscli explain --type traefik --file "$f" 2>&1 | grep -c "Scenarios\|http-crawl-non_statics"
  docker exec "$CS_CONTAINER" rm -f "$f" >/dev/null 2>&1; rm -f "$f"
}
n=$(burst tech-radar@file /_next/data/abc/devops/x)
if [[ $n == 0 ]]; then echo "PASS 120 prefetch lines: no scenario fed"; else echo "FAIL 120 prefetch lines fed the scenario ($n)"; fail=1; fi
n=$(burst other@file /pages/p)
if [[ $n != 0 ]]; then echo "PASS 120 page requests elsewhere: still feed the scenario"; else echo "FAIL 120 page requests did not feed the scenario"; fail=1; fi
exit $fail
