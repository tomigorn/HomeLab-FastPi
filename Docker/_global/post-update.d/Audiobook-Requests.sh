# Audiobook-Requests customizations (Docker/CUSTOMIZATIONS.md "Audiobook-Requests"). ABR settings are read with the API key, never printed.
ARD=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../Audiobook-Requests" && pwd)
abr_get() { sudo -n cat "$ARD/secrets/abr_api_key" | python3 -c 'import json,sys,urllib.request
k = sys.stdin.read().strip()
r = urllib.request.Request("http://10.24.25.4:8000" + sys.argv[1], headers={"Authorization": "Bearer " + k})
d = json.load(urllib.request.urlopen(r, timeout=10))
print(eval(sys.argv[2], {"d": d}))' "$@" 2>&1 | tail -1; }
# books-proxy admits only Traefik and itself: direct checks run inside the container.
bp() { docker exec books-proxy curl -s -m 5 "$@"; }
BP=http://127.0.0.1:8080
if want abr; then
  check abr.image-pin '^markbeep/audiobookrequest:[0-9.]+@sha256:' "$(docker inspect -f '{{.Config.Image}}' audiobookrequest)"
  check abr.prowlarr-passthrough '^http://audiobook-importer:8000/prowlarr \[3030\]$' "$(abr_get /api/settings/prowlarr '" ".join(map(str, (d["base_url"], d["selected_categories"])))')"
  check abr.auto-download '^True$' "$(abr_get /api/settings/download 'd["auto_download"]')"
  check abr.webhook '^True http://audiobook-importer:8000/abr onSuccessfulDownload$' "$(abr_get /api/settings/notifications '" ".join(str(n.get(k)) for n in (d if isinstance(d, list) else d.get("notifications", [])) if n.get("name") == "audiobook-importer" for k in ("enabled", "url", "event"))')"
  check abr.abs-via-importer '^http://audiobook-importer:8000/abs False$' "$(abr_get /api/settings/audiobookshelf '" ".join(map(str, (d["abs_base_url"], d["abs_check_downloaded"])))')"
  check abr.oidc '^oidc abr_groups https None$' "$(abr_get /api/settings/security '" ".join(map(str, (d["login_type"], d["oidc_group_claim"], d["oidc_redirect_scheme"], d["force_login_type"])))')"
  check abr.oidc-redirect '^https://sso\.holy-grail\.ch/application/o/authorize/' "$(bp -o /dev/null -w '%{redirect_url}' $BP/auth/login | cut -c1-55)"
  check abr.forwarded-ips '^forwarded-allow-ips=10\.24\.25\.6$' "$(docker inspect -f '{{json .Config.Entrypoint}} {{json .Config.Cmd}}' audiobookrequest | grep -o 'forwarded-allow-ips=[0-9.]*' | head -1)"
fi
if want books-proxy; then
  check books.links-inject '^_hg/links\.js 1$' "$(echo "$(bp "$BP/auth/login?backup=1" | grep -o '_hg/links.js' | head -1) $(bp $BP/_hg/links.js | grep -c 'requests.holy-grail.ch')")"
  check books.all-requests '^200 401$' "$(echo "$(bp -o /dev/null -w '%{http_code}' $BP/_hg/requests/) $(bp -o /dev/null -w '%{http_code}' $BP/_hg/requests/data.json)")"
  check books.quota '^204 2 2$' "$(echo "$(docker exec books-proxy wget -q -S -O /dev/null --header 'X-Original-Method: GET' http://audiobook-importer:8000/gate 2>&1 | grep -o 'HTTP/1.[01] [0-9]*' | awk '{print $2}') $(docker exec books-proxy grep -c 'auth_request /_gate;' /etc/nginx/nginx.conf) $(docker exec books-proxy grep -c 'js_content gate.manual;' /etc/nginx/nginx.conf)")"
  check books.owned '^_hg/owned\.js 200 401$' "$(echo $(bp "$BP/auth/login?backup=1" | grep -o '_hg/owned\.js' | head -1) $(bp -o /dev/null -w '%{http_code}' $BP/_hg/owned.js) $(bp -o /dev/null -w '%{http_code}' "$BP/_hg/owned.json?asin=B07HHH7L77"))"
  check books.owned-block '^\{"detail":"Already in the library: The Hunger Games \(EN\)[^}]*\} 409$' "$(bp -w ' %{http_code}' -X POST -H 'X-authentik-username: post-update-nobody' $BP/api/requests/B07HHH7L77)"
  check books.bar-inject '^_hg/bar/bar-early\.js _hg/bar/bar\.css _hg/bar/tip\.js _hg/bar/bar\.js 200 200 200$' "$(echo $(bp "$BP/auth/login?backup=1" | grep -o '_hg/bar/[a-z-]*\.\(js\|css\)"' | tr -d '"' | uniq) $(bp -o /dev/null -w '%{http_code}' $BP/_hg/bar/bar.js) $(bp -o /dev/null -w '%{http_code}' $BP/_hg/bar/tip.js) $(bp -o /dev/null -w '%{http_code}' $BP/_hg/bar/bar-early.js))"
  check books.bar-data '^fresh ok active$' "$(python3 -c 'import datetime as d,json,sys
j = json.load(sys.stdin); age = d.datetime.now(d.timezone.utc) - d.datetime.fromisoformat(j["generated"].replace("Z", "+00:00"))
print("fresh" if age.total_seconds() < 300 else "stale", "ok" if j["ok"] and j["storage"] else "not-ok")' < /var/lib/abr-bar/usage.json 2>&1 | tail -1) $(systemctl is-active abr-bar-usage.timer)"
  check books.bar-unauth '^302 sso 302 sso 302 sso 302 sso$' "$(cf=$(dig +short @1.1.1.1 books.holy-grail.ch A | grep -m1 -E '^[0-9.]+$'); for ip in 192.168.1.2 $cf; do for p in usage.json my-quota.json; do curl -s -m 10 -o /dev/null --resolve books.holy-grail.ch:443:$ip -w '%{http_code} %{redirect_url}\n' https://books.holy-grail.ch/_hg/bar/$p | sed -E 's#https://(sso)\.holy-grail\.ch/.*#\1#'; done; done | xargs)"
  check books.bar-needs-abr-session '^401 401$' "$(for p in usage.json my-quota.json; do bp -o /dev/null -w '%{http_code} ' "$BP/_hg/bar/$p"; done | xargs)"
  check books.mam-inject '^_hg/mam\.js 200$' "$(echo $(bp "$BP/auth/login?backup=1" | grep -o '_hg/mam\.js' | head -1) $(bp -o /dev/null -w '%{http_code}' $BP/_hg/mam.js))"
  check books.mam-unsatisfied '^ok [0-9]+/[0-9]+$' "$(python3 -c 'import json,sys
m = json.load(sys.stdin).get("mam") or {}
print("ok" if m.get("ok") else "not-ok", "%s/%s" % (m.get("unsatisfied"), m.get("limit")))' < /var/lib/abr-bar/usage.json 2>&1 | tail -1)"
  check books.library '^200 401 401 401 _hg/sizes\.js [1-9]$' "$(echo $(for p in /_hg/library/ /_hg/library/data.json /_hg/library/cover/x /_hg/sizes.json; do bp -o /dev/null -w '%{http_code} ' "$BP$p"; done) $(bp "$BP/auth/login?backup=1" | grep -o '_hg/sizes\.js' | head -1) $(bp $BP/_hg/links.js | grep -c '/_hg/library/'))"
  check books.peers-denied '^403 403 403 200$' "$(echo $(curl -s -m 5 -o /dev/null -w '%{http_code} ' http://10.24.25.6:8080/_hg/requests/data.json) $(curl -s -m 5 -o /dev/null -w '%{http_code} ' http://10.24.25.6:8080/) $(docker exec audiobookrequest python3 -c 'import urllib.request,urllib.error
try: print(urllib.request.urlopen("http://books-proxy:8080/_hg/requests/data.json", timeout=5).status)
except urllib.error.HTTPError as e: print(e.code)' 2>&1 | tail -1) $(docker exec traefik wget -q -S -O /dev/null http://10.24.25.6:8080/_hg/health 2>&1 | grep -o 'HTTP/1.[01] [0-9]*' | awk 'NR==1{print $2}'))"
  check books.requests-unauth '^302 sso$' "$(curl -s -m 10 -o /dev/null --resolve books.holy-grail.ch:443:192.168.1.2 -w '%{http_code} %{redirect_url}' https://books.holy-grail.ch/_hg/requests/data.json | sed -E 's#https://(sso)\.holy-grail\.ch/.*#\1#')"
  check books.bar-shared '^(same|skipped: beefy not reachable \(not woken\))$' "$(bash "$ARD/scripts/sync-bar.sh" --check 2>&1 | tail -1)"
  ours() { [[ $(bp "$BP$1" | sha256sum) == "$(sha256sum 2>/dev/null < "$ARD/books-proxy/www/icons/${1##*/}")" ]]; }
  check books.icons '^5/5 ours, favicon\.ico ours$' "$(n=0 t=0; for h in $(bp "$BP/auth/login?backup=1" | tr '\n' ' ' | grep -oE '<link[^>]*rel="(icon|apple-touch-icon|manifest)"[^>]*>' | grep -oE 'href="[^"?]*' | cut -d'"' -f2); do t=$((t+1)); [[ $h == /_hg/icons/* ]] && ours "$h" && n=$((n+1)); done; echo "$n/$t ours, favicon.ico $(ours /favicon.ico && echo ours || echo other)")"
  check books.report '^200 200 401 401 1 1$' "$(echo $(for p in /_hg/report/ /_hg/report/report.js /_hg/report/api/reports; do bp -o /dev/null -w '%{http_code} ' "$BP$p"; done) $(bp -o /dev/null -w '%{http_code}' -X POST -H 'Content-Type: application/json' -d '{}' $BP/_hg/report/api/reports/edit) $(bp $BP/_hg/links.js | grep -c '"/_hg/report/"') $(bp $BP/_hg/library/library.js | grep -c '/_hg/report/?item='))"
  check books.report-notify '^active same same$' "$(echo $(systemctl is-active abr-report-notify.path) $(cmp -s "$ARD/scripts/report-notify.sh" /usr/local/lib/abr-report-notify/report-notify.sh && echo same || echo differs) $(cmp -s "$ARD/systemd/abr-report-notify.service" /etc/systemd/system/abr-report-notify.service && cmp -s "$ARD/systemd/abr-report-notify.path" /etc/systemd/system/abr-report-notify.path && echo same || echo differs))"
  check books.admin-only-downloads '^403 403$' "$(for p in /wishlist/hx-auto-download/B000CHECK0 /api/requests/B000CHECK0/auto-download; do bp -o /dev/null -w '%{http_code}\n' -X POST -H 'X-authentik-groups: streaming-requesters' "$BP$p"; done | xargs)"
fi
if want importer; then
  check importer.health '^ok$' "$(curl -s -m 5 http://10.24.25.5:8000/health)"
  check importer.library '^True 0 dict$' "$(echo $(docker exec books-proxy wget -q -O - --header 'X-authentik-username: post-update-nobody' http://audiobook-importer:8000/library | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["noAbsUser"], d["count"])' 2>&1 | tail -1) $(docker exec books-proxy wget -q -O - --header 'X-authentik-username: post-update-nobody' http://audiobook-importer:8000/sizes | python3 -c 'import json,sys; print(type(json.load(sys.stdin)).__name__)' 2>&1 | tail -1))"
  check importer.abs-readonly-gate '^404$' "$(curl -s -m 5 -o /dev/null -w '%{http_code}' -X POST http://10.24.25.5:8000/abs/api/libraries/x/scan)"
  check importer.callers '^403 403 403 403 403 403 403 403 403$' "$(for p in /quota /gate /owned /all-requests /prowlarr/torrent /library /library-cover/x /sizes /counts; do curl -s -m 5 -o /dev/null -w '%{http_code}\n' "http://10.24.25.5:8000$p"; done | xargs)"
  check importer.post-callers '^403 403 403$' "$(for p in /abr /prowlarr/api/v1/search /gate; do curl -s -m 5 -o /dev/null -w '%{http_code}\n' -X POST -d '{}' "http://10.24.25.5:8000$p"; done | xargs)"
  check importer.my-quota '^403 400$' "$(echo $(curl -s -m 5 -o /dev/null -w '%{http_code}' http://10.24.25.5:8000/my-quota) $(docker exec books-proxy wget -q -S -O /dev/null http://audiobook-importer:8000/my-quota 2>&1 | grep -o 'HTTP/1.[01] [0-9]*' | awk 'NR==1{print $2}'))"
  check importer.owned '^False dict$' "$(docker exec books-proxy wget -q -O - --header 'X-authentik-username: post-update-nobody' 'http://audiobook-importer:8000/owned?asin=B07HHH7L77' | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["admin"], type(d["books"]).__name__)' 2>&1 | tail -1)"
  check importer.counts '^\{"open":[0-9]+,"failed":[0-9]+\}$' "$(docker exec traefik wget -qO- -T 8 http://10.24.25.5:8000/counts 2>&1)"
  check importer.reports-callers '^403 403 403$' "$(echo $(curl -s -m 5 -o /dev/null -w '%{http_code}' http://10.24.25.5:8000/reports) $(curl -s -m 5 -o /dev/null -w '%{http_code}' -X POST -H 'Content-Type: application/json' -d '{}' http://10.24.25.5:8000/reports) $(docker exec books-proxy wget -q -S -O /dev/null --header 'Content-Type: application/json' --post-data '{}' http://audiobook-importer:8000/reports 2>&1 | grep -o 'HTTP/1.[01] [0-9]*' | awk 'NR==1{print $2}'))"
  check importer.reports-store '^(ok|none yet)$' "$(f="$ARD/data/reports.json"; if sudo -n test -e "$f"; then sudo -n jq -e '.reports | type == "array"' "$f" >/dev/null 2>&1 && echo ok || echo broken; else echo 'none yet'; fi)"
  check importer.image '^audiobook-importer:local ok$' "$(echo $(docker inspect -f '{{.Config.Image}}' audiobook-importer) $(docker exec audiobook-importer /audiobook-importer --health >/dev/null 2>&1 && echo ok))"
fi
