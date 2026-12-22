# WG Chores demo customizations (Docker/CUSTOMIZATIONS.md "WG-Chores-Demo"): local accounts, no registration, nightly reset.
if want wg-chores-demo; then
  IP=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' wg-chores-demo 2>/dev/null)
  check wgcdemo.hardening '^65065:65065 true \[ALL\] healthy$' "$(docker inspect -f '{{.Config.User}} {{.HostConfig.ReadonlyRootfs}} {{.HostConfig.CapDrop}} {{.State.Health.Status}}' wg-chores-demo 2>&1)"
  check wgcdemo.network '^traefik_wg_chores_demo 10\.24\.27\.4 TRUSTED_PROXIES=10\.24\.27\.3$' "$(docker inspect -f '{{range $n, $c := .NetworkSettings.Networks}}{{$n}} {{$c.IPAddress}} {{end}}{{println}}{{range .Config.Env}}{{println .}}{{end}}' wg-chores-demo 2>&1 | grep -E '^traefik|^TRUSTED_PROXIES=' | tr '\n' ' ' | sed 's/ *$//; s/  */ /g')"
  shared=$(comm -12 <(docker inspect -f '{{range $n, $c := .NetworkSettings.Networks}}{{println $n}}{{end}}' wg-chores-demo | sort -u | grep .) <(docker inspect -f '{{range $n, $c := .NetworkSettings.Networks}}{{println $n}}{{end}}' wg-chores-v2 | sort -u | grep .) | tr '\n' ' ')
  check wgcdemo.isolated-from-v2 '^none$' "${shared:-none}"
  check wgcdemo.healthz '^ok$' "$(curl -s -m 5 "http://$IP:8080/healthz")"
  check wgcdemo.config '^local=True registration=False oidc=None$' "$(curl -s -m 5 "http://$IP:8080/api/v1/config" | python3 -c 'import json,sys; c=json.load(sys.stdin); print("local=%s registration=%s oidc=%s" % (c["local_accounts"], c["open_registration"], c["oidc"]))' 2>&1)"
  check wgcdemo.route-headers '^200 csp hsts$' "$(curl -s -m 10 -o /dev/null -D - --resolve wg-chores-demo.holy-grail.ch:443:192.168.1.2 https://wg-chores-demo.holy-grail.ch/ | tr -d '\r' | awk 'NR==1{c=$2} tolower($0)~/^content-security-policy: default-src/{s=s" csp"} tolower($0)~/^strict-transport-security: max-age=31536000/{s=s" hsts"} END{print c s}')"
  check wgcdemo.reset-timer '^active enabled$' "$(echo "$(systemctl is-active wg-chores-demo-reset.timer) $(systemctl is-enabled wg-chores-demo-reset.timer 2>&1)")"
fi
