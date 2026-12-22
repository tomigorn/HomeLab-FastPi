# Due-Dates customizations (Docker/CUSTOMIZATIONS.md "Due-Dates").
if want due-dates; then
  check due.health '^200$' "$(docker exec due-dates /due-dates health && echo 200)"
  check due.local-networks '403' "$(docker exec claude-mockups curl -sk -m 8 -o /dev/null -w '%{http_code}' --resolve due-dates.holy-grail.ch:443:172.24.255.3 https://due-dates.holy-grail.ch/)"
  check due.json-local-networks '403' "$(docker exec claude-mockups curl -sk -m 8 -o /dev/null -w '%{http_code}' --resolve due-dates.holy-grail.ch:443:172.24.255.3 https://due-dates.holy-grail.ch/due-dates.json)"
  check due.forged-header '403' "$(docker exec claude-mockups wget -q -S -T 8 --header 'X-authentik-username: tomigorn' -O /dev/null http://due-dates:8080/ 2>&1 | grep -m1 -o 'HTTP/[0-9.]* [0-9]*')"
  check due.referrer-policy '^same-origin$' "$(grep -A6 '^    due-dates-secure-headers:' /home/pi/Projects/Docker/Traefik/traefik/dynamic/due-dates.yml | grep -o 'referrerPolicy: "[a-z-]*"' | cut -d'"' -f2)"
  check due.state-dir '^pi:65064 2775$' "$(stat -c '%U:%g %a' /var/lib/due-dates)"
  check due.source-valid '^ok$' "$(/usr/local/bin/due-dates md >/dev/null && echo ok)"
fi
