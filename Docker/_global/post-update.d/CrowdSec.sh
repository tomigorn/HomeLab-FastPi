# CrowdSec customizations (Docker/CUSTOMIZATIONS.md "CrowdSec").
CSD=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../CrowdSec" && pwd)
HD=${HOME_DDNS:-$(sed -n 's/^HOME_DDNS=//p' "$CSD/../DDNS/.env" 2>/dev/null)}   # home DDNS name, Docker/DDNS/.env
if want crowdsec; then
  check cs.collections '^ok$' "$(docker exec crowdsec cscli collections list -o json 2>/dev/null | python3 -c 'import json,sys; n={c["name"] for c in json.load(sys.stdin)["collections"] if c.get("status","").find("enabled")>=0 or c.get("local_version")}; w={"crowdsecurity/traefik","crowdsecurity/http-cve","crowdsecurity/base-http-scenarios","firix/authentik","crowdsecurity/appsec-virtual-patching","crowdsecurity/appsec-generic-rules"}; print("ok" if w<=n else "missing " + " ".join(sorted(w-n)))' 2>&1 | tail -1)"
  check cs.acquis-traefik '^[1-9]' "$(docker exec crowdsec cscli metrics show acquisition 2>/dev/null | grep -c 'traefik/access.log')"
  check cs.acquis-authentik '^[1-9]' "$(docker exec crowdsec cscli metrics show acquisition 2>/dev/null | grep -c 'docker:authentik-server')"
  check cs.allowlist-home 'is allowlisted' "$(docker exec crowdsec cscli allowlists check "$(dig +short "${HD:-HOME_DDNS-unset}" @1.1.1.1 | tail -1)" 2>&1 | tail -1)"
  check cs.requests-signed-in '^(PASS.*){24}$' "$("$CSD"/tests/test_requests_whitelist.sh 2>&1 | xargs)"
  check cs.requests-signed-in-loaded 'requests-signed-in.*enabled' "$(docker exec crowdsec cscli parsers list 2>&1 | grep requests-signed-in)"
  check cs.tech-radar-prefetch 'tech-radar-prefetch.*enabled' "$(docker exec crowdsec cscli parsers list 2>&1 | grep tech-radar-prefetch)"
  check cs.appsec-sso '^0 failed$' "$("$CSD"/tests/test_appsec.sh 2>&1 | tail -1)"
  check cs.lapi 'successfully' "$(docker exec crowdsec cscli lapi status 2>&1 | tail -1)"
  check cs.bouncer-pull '^yes$' "$(docker exec crowdsec cscli bouncers list -o json 2>/dev/null | python3 -c 'import json,sys,datetime as d; n=d.datetime.now(d.timezone.utc); print("yes" if any(b.get("last_pull") and (n-d.datetime.fromisoformat(b["last_pull"].replace("Z","+00:00"))).total_seconds()<600 for b in json.load(sys.stdin)) else "no")')"
fi
check cs.units '^active active$' "$(systemctl is-active crowdsec-exporter.timer crowdsec-autoupdate.timer | xargs)"
