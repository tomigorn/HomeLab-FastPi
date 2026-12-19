# Tower waker customizations (Docker/CUSTOMIZATIONS.md "Tower-Waker"). Never wakes tower: every request here is refused or read-only.
if want waker; then
  check tower-waker.status '"up": (true|false), "waited_seconds": ' "$(curl -s -m 5 http://192.168.1.2:9002/status)"
  check tower-waker.version '^same$' "$(v=$(curl -s -m 5 http://192.168.1.2:9002/nc | grep -oE 'v[0-9]+\.[0-9]+\.[0-9]+' | head -1); r=$(cat "$(dirname "${BASH_SOURCE[0]}")/../../Tower-Waker/app/VERSION"); [[ $v == "v$r" ]] && echo same || echo "page ${v:-none} repo $r")"
  check tower-waker.wake-csrf '^403 403$' "$(u=http://192.168.1.2:9002/wake; echo "$(curl -s -m 5 -o /dev/null -w '%{http_code}' -X POST $u) $(curl -s -m 5 -o /dev/null -w '%{http_code}' -X POST -H 'X-Wake: 1' -H 'Origin: https://evil.example.com' $u)")"   # D-11
fi
if want waker; then
  check tower-waker.metrics '^phase$' "$(grep -q '^tower_wake_phase{phase="idle"}' /var/lib/node-exporter/textfile/tower_wake.prom 2>/dev/null && echo phase || echo missing)"
  check tower-waker.routes '^ok [1-9][0-9]* tower routers gated$' "$(python3 "$(dirname "${BASH_SOURCE[0]}")/../../Tower-Waker/tests/check_tower_routes.py" 2>&1)"
  check tower-waker.maintenance '^enabled same$' "$(d=$(dirname "${BASH_SOURCE[0]}")/../../Tower-Waker/scripts; u=$HOME/.config/systemd/user; if XDG_RUNTIME_DIR=${XDG_RUNTIME_DIR:-/run/user/$(id -u)} systemctl --user is-enabled tower-maintenance.timer >/dev/null 2>&1 && cmp -s $d/tower-maintenance.timer $u/tower-maintenance.timer && cmp -s $d/tower-maintenance.service $u/tower-maintenance.service; then echo enabled same; else echo 'not enabled or units differ'; fi)"
fi
