# AdGuard Home customizations (Docker/CUSTOMIZATIONS.md "adguard").
if want adguardhome; then
  check adg.users '^\[.authentik-proxy.\] \[.auth_attempts: 5., .block_auth_min: 15.\]$' "$(docker exec adguardhome cat /opt/adguardhome/conf/AdGuardHome.yaml | python3 -c 'import re,sys; t=sys.stdin.read(); print(re.findall(r"^\s+- name: (\S+)\n\s+password:", t, re.M), re.findall(r"auth_attempts: \d+|block_auth_min: \d+", t))' 2>&1)"
  check adg.local-zone '^192\.168\.1\.2$' "$(dig +short +time=3 @192.168.1.2 sso.holy-grail.ch | head -1)"
  check adg.upstream-quad9 '^https://dns\.quad9\.net/dns-query tls://dns\.quad9\.net \[/galaxus\.box/\]192\.168\.1\.1 \[//\]192\.168\.1\.1 \| 9\.9\.9\.9 149\.112\.112\.112 2620:fe::fe 2620:fe::9 \| dnssec=true SERVFAIL$' "$(docker exec adguardhome cat /opt/adguardhome/conf/AdGuardHome.yaml | python3 -c 'import sys,yaml; d=yaml.safe_load(sys.stdin)["dns"]; print(*d["upstream_dns"], "|", *d["bootstrap_dns"], "|", "dnssec=" + str(d["enable_dnssec"]).lower(), end=" ")' 2>&1; dig +time=5 @192.168.1.2 dnssec-failed.org | grep -o 'status: [A-Z]*' | cut -d' ' -f2)"
  check adg.resolves '^[0-9.]+$' "$(dig +short +time=3 @192.168.1.2 example.com | head -1)"
  check adg.anon-refused '^40[13]$' "$(curl -s -m 5 -o /dev/null -w '%{http_code}' http://192.168.1.2:3000/control/status)"
  check adg.ui-sso 'sso\.holy-grail\.ch' "$(curl -sk -m 10 -o /dev/null -w '%{redirect_url}' --resolve adguard.holy-grail.ch:443:192.168.1.2 https://adguard.holy-grail.ch/ | cut -c1-40)"
fi
