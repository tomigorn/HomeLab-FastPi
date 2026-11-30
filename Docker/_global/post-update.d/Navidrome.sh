# Navidrome customizations (Docker/CUSTOMIZATIONS.md "Navidrome").
if want navidrome; then
  check navidrome.version-pin '^navidrome/navidrome:0\.65\.0$' "$(docker inspect -f '{{.Config.Image}}' navidrome 2>&1)"
  check navidrome.extauth '^172\.24\.255\.3/32 X-authentik-username$' "$(docker exec navidrome sh -c 'echo $ND_EXTAUTH_TRUSTEDSOURCES $ND_EXTAUTH_USERHEADER' 2>&1)"
  # a forged user header from an untrusted source (the container's own network address) gets no login
  check navidrome.forged-header '"status":"failed"' "$(docker exec navidrome wget -qO- -T 5 --header 'X-authentik-username: admin' 'http://navidrome:4533/rest/ping.view?v=1.16.1&c=post-update-check&f=json' 2>&1 | head -c 200)"
  check navidrome.music-readonly '^read-only$' "$(docker exec navidrome sh -c 'touch /music/.w 2>/dev/null && rm /music/.w && echo writable || echo read-only')"
  check navidrome.forward-auth '^https://sso\.holy-grail\.ch/application/o/authorize/' "$(curl -sk -m 10 -o /dev/null -w '%{redirect_url}' --resolve music.holy-grail.ch:443:192.168.1.2 https://music.holy-grail.ch/ | cut -c1-60)"
  # Basic auth is not intercepted (no app passwords): /rest without a Holy Grail session gets the login redirect, never Navidrome
  check navidrome.rest-basic-auth '^302 https://sso\.holy-grail\.ch/' "$(curl -sk -m 10 -o /dev/null -w '%{http_code} %{redirect_url}' -u nobody:wrong --resolve music.holy-grail.ch:443:192.168.1.2 'https://music.holy-grail.ch/rest/ping.view?v=1.16.1&c=check&f=json' | cut -c1-40)"  # deliberately wrong test credential; gitleaks:allow leak-check: ok
  check navidrome.ping '^ok$' "$(docker exec navidrome wget -qO /dev/null -T 5 http://127.0.0.1:4533/ping && echo ok)"
  # Jellyfin API for Finamp (/jellyfin, no forward auth): Quick Connect is the only way in
  jf=https://music.holy-grail.ch/jellyfin
  jfc() { curl -sk -m 10 --resolve music.holy-grail.ch:443:192.168.1.2 "$@"; }
  mb='Authorization: MediaBrowser Client="post-update-check", Device="fastpi", DeviceId="post-update-check", Version="1"'
  check navidrome.jellyfin-on '^200 Holy Grail Music$' "$(jfc -w '%{http_code}' "$jf/System/Info/Public" -o /dev/null) $(jfc "$jf/System/Info/Public" | sed -n 's/.*"ServerName":"\([^"]*\)".*/\1/p')"
  check navidrome.jellyfin-headers '^noindex, nofollow$' "$(jfc -o /dev/null -D - "$jf/System/Info/Public" | tr -d '\r' | sed -n 's/^[Xx]-[Rr]obots-[Tt]ag: //p')"
  # password login refused at Traefik, any case or slashes
  check navidrome.jellyfin-password-block '^403 403$' "$(jfc -o /dev/null -w '%{http_code}' -X POST -H "$mb" -H 'Content-Type: application/json' -d '{"Username":"x","Pw":"y"}' "$jf/Users/AuthenticateByName") $(jfc -o /dev/null -w '%{http_code}' -X POST -H "$mb" -d '{}' "$jf//users//authenticatebyname/")"
  # a forged Authentik header on /jellyfin is blanked before Navidrome: no session
  check navidrome.jellyfin-forged-header '^401$' "$(jfc -o /dev/null -w '%{http_code}' -H 'X-authentik-username: admin' "$jf/Users/Me")"
  # Quick Connect: a code is issued, and without approval the secret gives no token
  qc=$(jfc -X POST -H "$mb" "$jf/QuickConnect/Initiate")
  secret=$(sed -n 's/.*"Secret":"\([^"]*\)".*/\1/p' <<<"$qc")
  check navidrome.jellyfin-quickconnect '^code=[0-9]{6} authenticated=false redeem=[45][0-9][0-9]$' "code=$(sed -n 's/.*"Code":"\([^"]*\)".*/\1/p' <<<"$qc") authenticated=$(jfc -H "$mb" "$jf/QuickConnect/Connect?Secret=$secret" | sed -n 's/.*"Authenticated":\([a-z]*\).*/\1/p') redeem=$(jfc -o /dev/null -w '%{http_code}' -X POST -H "$mb" -H 'Content-Type: application/json' -d "{\"Secret\":\"$secret\"}" "$jf/Users/AuthenticateWithQuickConnect")"
fi
