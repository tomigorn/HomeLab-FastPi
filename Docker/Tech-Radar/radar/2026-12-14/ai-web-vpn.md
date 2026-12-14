---
title: "Web-VPN (gluetun for the AI)"
ring: learning
quadrant: devops
tags: [ai-server, ai, security, network]
---

Every web request the uncensored model causes leaves the house only through a ProtonVPN WireGuard tunnel.
- **Tunnel:** gluetun with a kill switch and its own DNS · no tunnel, no web: search fails instead of going direct
- **Inside it:** SearXNG, our fetcher and the YaCy index share its network
- **Egress:** the host firewall allows only the WireGuard port out
- **Key:** needs its own Proton key, never the one of the download VPN
- **Status:** built and tested · paused until the tunnel has its own key

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [SearXNG](https://stack.holy-grail.ch/services/searxng) · [web-fetch](https://stack.holy-grail.ch/services/web-fetch) · [YaCy](https://stack.holy-grail.ch/services/yacy) · [Gluetun (downloads)](https://stack.holy-grail.ch/devops/gluetun)
