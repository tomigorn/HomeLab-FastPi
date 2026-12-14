---
title: "Traefik"
ring: production
quadrant: services
tags: [fastpi, network, security]
---

The reverse proxy in front of every web service.
- **Runs on:** fastpi
- **Login:** requests without a login are sent to the login page
- **Admin tools:** reachable from the LAN or VPN only
- **Plugins:** two local ones (real client IP, CrowdSec bouncer) instead of downloads from a registry

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Authentik](https://stack.holy-grail.ch/services/authentik) · [CrowdSec](https://stack.holy-grail.ch/services/crowdsec) · [Cloudflare](https://stack.holy-grail.ch/services/cloudflare)
