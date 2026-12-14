---
title: "AI direct HTTPS and own outpost"
ring: production
quadrant: services
tags: [fastpi, ai, sso, security, network]
---

The AI chat is reached on the home IP, so Cloudflare cannot read chats, files or logins.
- **Path:** TLS ends at Traefik on fastpi · TLS 1.3 preferred, strict headers, CrowdSec and rate limit
- **Login:** a dedicated Authentik proxy outpost on its own hostname without Cloudflare · other apps keep the normal SSO
- **Forwarded headers:** not trusted on this entrypoint, so the client IP is the TCP peer
- **Monitoring:** external reachability probe and certificate expiry alert
- **HSTS preload:** the whole domain is submitted to the browsers' preload list

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Authentik](https://stack.holy-grail.ch/services/authentik) · [Traefik](https://stack.holy-grail.ch/services/traefik) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [Cloudflare](https://stack.holy-grail.ch/services/cloudflare)
