# Docker socket proxy customizations (Docker/CUSTOMIZATIONS.md "Docker-Socket-Proxy"): env allow-lists and haproxy overlays.
DSPD=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../Docker-Socket-Proxy" && pwd)
if want socket-proxy-ro; then
  check dsp.ro-env '^CONTAINERS EVENTS IMAGES INFO PING VERSION$' "$(docker inspect -f '{{range .Config.Env}}{{println .}}{{end}}' socket-proxy-ro | grep -E '=1$' | cut -d= -f1 | sort | xargs)"
  check dsp.ro-denies-post '^200 403$' "$(echo "$(docker exec telegraf curl -s -m 5 -o /dev/null -w '%{http_code}' http://socket-proxy-ro:2375/version) $(docker exec telegraf curl -s -m 5 -o /dev/null -w '%{http_code}' -X POST http://socket-proxy-ro:2375/containers/post-update-check/restart)")"
fi
if want socket-proxy-autoheal socket-proxy-portupdater; then
  check dsp.haproxy-overlays '^match match$' "$(for c in autoheal portupdater; do [[ $(docker exec socket-proxy-$c cat /usr/local/etc/haproxy/haproxy.cfg | sha256sum) == "$(sha256sum < "$DSPD/$c-haproxy.cfg")" ]] && echo match || echo "$c differs"; done | xargs)"
  check dsp.autoheal-denies '^403$' "$(docker exec autoheal-mouse curl -s -m 5 -o /dev/null -w '%{http_code}' http://socket-proxy-autoheal:2375/info)"
  check dsp.portupdater-scope '^200 403$' "$(echo "$(docker exec port_updater /port-updater probe http://socket-proxy-portupdater:2375/containers/gluetun_mouse/json) $(docker exec port_updater /port-updater probe http://socket-proxy-portupdater:2375/containers/traefik/json)")"
fi
if want socket-proxy-crowdsec; then
  check dsp.crowdsec-scope '^match 200 403$' "$([[ $(docker exec socket-proxy-crowdsec cat /usr/local/etc/haproxy/haproxy.cfg | sha256sum) == "$(sha256sum < "$DSPD/crowdsec-haproxy.cfg")" ]] && echo match || echo differs) $(docker exec crowdsec wget -q -O /dev/null -S http://socket-proxy-crowdsec:2375/version 2>&1 | grep -o 'HTTP/1.[01] [0-9]*' | tail -1 | cut -d' ' -f2) $(docker exec crowdsec wget -q -O /dev/null -S --post-data= http://socket-proxy-crowdsec:2375/containers/post-update-check/restart 2>&1 | grep -o 'HTTP/1.[01] [0-9]*' | tail -1 | cut -d' ' -f2)"
fi
check dsp.image-pin '^pinned 5/5, running = pin 5/5$' "$(docker compose --project-directory "$DSPD" config --format json 2>/dev/null | python3 -c 'import json, subprocess, sys
s = {k: v for k, v in json.load(sys.stdin)["services"].items() if k in sys.argv[1:]}
i = lambda *a: subprocess.run(["docker", *a], capture_output=True, text=True).stdout.strip()
p = sum("@sha256:" in v["image"] for v in s.values())
r = sum(i("image", "inspect", "-f", "{{.Id}}", v["image"]) == i("inspect", "-f", "{{.Image}}", v["container_name"]) != "" for v in s.values())
print(f"pinned {p}/{len(s)}, running = pin {r}/{len(s)}")' socket-proxy-ro socket-proxy-autoheal socket-proxy-portupdater socket-proxy-crowdsec socket-proxy-unix)"   # A-30
