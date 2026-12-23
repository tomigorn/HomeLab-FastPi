# NetAlertX customizations (Docker/CUSTOMIZATIONS.md "NetAlertX").
NATD=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../NetAlertX" && pwd)
if want netalertx; then
  check netalertx.ui-bind '^172\.24\.0\.1:20211 lan=000$' "$(ss -ltnH 'sport = :20211' | awk '{print $4}' | sort -u | xargs) lan=$(curl -s -m 5 -o /dev/null -w '%{http_code}' http://192.168.1.2:20211/)"
  check netalertx.guard '^traefik=20211 prometheus=20212$' "$(sudo -n iptables -S HOST-GUARD 2>&1 | awk '/172.24.255.3.*20211/{t="traefik=20211"} /192.168.208.9.*20212/{p="prometheus=20212"} END{print t, p}')"
  check netalertx.forward-auth 'sso\.holy-grail\.ch' "$(curl -s -m 10 -o /dev/null -w '%{redirect_url}' --resolve netalertx.holy-grail.ch:443:192.168.1.2 https://netalertx.holy-grail.ch/ | cut -c1-40)"
  # ARP scan as uid 20211 needs the file caps on arp-scan, which no-new-privileges would cancel (0 devices, "pcap_activate: no permission").
  check netalertx.arp-devices '^[3-9][0-9]*$|^[1-9][0-9]+$' "$(t=$(grep '^NETALERTX_API_TOKEN=' "$NATD/.env" | cut -d= -f2); curl -s -m 10 -H "Authorization: Bearer $t" http://127.0.0.1:20212/metrics | awk '/^netalertx_connected_devices /{print $2}')"
  check netalertx.prometheus-scrape '^1$' "$(curl -s -m 5 -G --data-urlencode 'query=up{job="netalertx"}' http://127.0.0.1:9090/api/v1/query | python3 -c 'import json,sys; print(json.load(sys.stdin)["data"]["result"][0]["value"][1])' 2>&1)"
fi
