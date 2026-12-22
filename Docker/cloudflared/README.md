# cloudflared

Cloudflare Tunnel (`terminal`/web routes are managed in the Cloudflare dashboard). Token in `secrets/tunnel_token.secret`.

| What | How |
|---|---|
| Image | pinned `cloudflare/cloudflared:2026.12.2` |
| Bump | read the [release notes](https://github.com/cloudflare/cloudflared/releases), edit the tag in `docker-compose.yaml`, `docker compose up -d` (tunnel bounces for seconds, owner approval) |
| Metrics | `--metrics 0.0.0.0:20241`, not published; Prometheus scrapes `cloudflared:20241` over `infra__cloudflare_default` |
| Alert | `CloudflaredTunnelDown` (see `grafana/README.md`) |
| Check | `docker exec cloudflared cloudflared tunnel --metrics localhost:20241 ready` |
| Routes | service `https://192.168.1.2:443`; Additional application settings → TLS: **Origin Server Name = the hostname**, No TLS Verify **off**, Match SNI to Host off (since 2026-12-22). Without the name Traefik refuses the handshake (`sniStrict`) and the site fails. Check: smoke test `tunnel verifies origin cert` |

Not through the tunnel (DNS only, home IP → Traefik `:8443`): `ai.holy-grail.ch`, `sso.holy-grail.ch` (since 2026-12-14, `docs/specs/sso-direct.md`). Their Public Hostnames in the dashboard are unused until deleted (✋ owner, reminders).
