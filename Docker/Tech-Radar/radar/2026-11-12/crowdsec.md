---
title: "CrowdSec"
ring: production
quadrant: services
tags: [security, fastpi, network]
---

Bans attackers at the edge.
- **How:** reads Traefik's access log · bans enforced on every public route
- **Blocklist:** community list of about 18,000 IPs · refreshed every 2 h
- **If it is down:** the edge keeps the last ban list instead of blocking everyone

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Traefik](https://stack.holy-grail.ch/services/traefik) · [Security monitoring](https://stack.holy-grail.ch/devops/security-monitoring)
