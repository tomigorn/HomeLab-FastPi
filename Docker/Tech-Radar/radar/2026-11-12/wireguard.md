---
title: "WireGuard"
ring: production
quadrant: services
tags: [network, fastpi, security]
---

VPN server for reaching the home network from outside.
- **Runs on:** fastpi (wg-easy) · public UDP port
- **Admin page:** login through Authentik only
- **Reach:** peers get the LAN; on fastpi only SSH, DNS and the web apps; on beefy only SSH and Jellyfin
- **Admin tools:** stay behind the single login

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Authentik](https://stack.holy-grail.ch/services/authentik) · [Traefik](https://stack.holy-grail.ch/services/traefik)
