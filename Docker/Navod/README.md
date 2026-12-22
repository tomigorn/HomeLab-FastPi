# Navod

Photo tutorials for the grandparents' iPad. App: `~/Documents/development/grandparents-tutorials` (site, Caddyfile, how to add a tutorial).

| What | Value |
|---|---|
| URL | https://navod.holy-grail.ch (Authentik, group `navod-users`; add a member: header of `../Authentik/scripts/provision-navod-sso.py`) |
| Container | `navod`, `caddy:2.11.9-alpine`, uid 65066, 64 MB RAM limit, read-only |
| Network | `traefik_proxy` 172.24.0.18 |
| Content | `/home/pi/Navod` → `/content:ro`, written through the Samba share `navod` (`../mouse`) |
| Traefik | `Traefik/traefik/dynamic/navod.yml` |
| Check | `curl -s -H 'Accept: application/json' http://172.24.0.18/content/` lists the tutorial folders |
