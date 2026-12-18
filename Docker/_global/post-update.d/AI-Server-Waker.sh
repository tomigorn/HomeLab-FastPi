# AI-Server-Waker customizations (Docker/CUSTOMIZATIONS.md "AI-Server-Waker"). Never wakes ai-server: every request here is refused or read-only.
if want waker; then
  check ai-waker.status '"phase": "idle", .*"power_cycled": false' "$(curl -s -m 5 http://192.168.1.2:9003/status)"
  check ai-waker.power-push-refused '^403 405$' "$(u=http://192.168.1.2:9003/power?w=7; echo "$(curl -s -m 5 -o /dev/null -w '%{http_code}' -X POST -H 'X-Power-Token: wrong' $u) $(curl -s -m 5 -o /dev/null -w '%{http_code}' $u)")"
  check ai-waker.power-push-fresh '^[1-9][0-9]*$' "$(docker logs --since 5m ai-server-waker 2>&1 | grep -c 'POST /power?w=.* 200')"   # HA pushed sensor.ai_power within 5 min: the plug cut needs a fresh reading
fi
