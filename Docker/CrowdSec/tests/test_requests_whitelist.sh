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
  if grep -q 'local/requests-signed-in' <<<"$out" && grep -q 'whitelisted' <<<"$out"; then got=whitelisted; else got=counted; fi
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
  "$ip - - [$ts] \"GET /_next/data/abc/devops/grafana.json HTTP/1.1\" 302 0 \"-\" \"-\" 6 \"tech-radar@file\" \"-\" 0ms"
exit $fail
