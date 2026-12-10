# MAM-Points customizations (Docker/CUSTOMIZATIONS.md "MAM-Points").
if want mam-points; then
  check mam.health '^200$' "$(docker exec mam-points /mam-points health && echo 200)"
  check mam.local-networks '403' "$(docker exec claude-mockups wget -q -S -T 8 --no-check-certificate --header 'Host: mam-points.holy-grail.ch' -O /dev/null https://172.24.255.3/ 2>&1 | grep -m1 -o 'HTTP/[0-9.]* [0-9]*')"
  check mam.forged-header '403' "$(docker exec claude-mockups wget -q -S -T 8 --header 'X-authentik-username: tomigorn' -O /dev/null http://mam-points:8080/ 2>&1 | grep -m1 -o 'HTTP/[0-9.]* [0-9]*')"
  check mam.state-dir '^pi:65067 2775$' "$(stat -c '%U:%g %a' /var/lib/mam-points)"
fi
