---
title: "Web-VPN (gluetun for the AI)"
ring: production
quadrant: devops
tags: [ai-server, ai, security, network]
---

Every web request of the AI models leaves the house only through a WireGuard tunnel of the VPN provider.
- **Tunnel:** gluetun with a kill switch and its own DNS · no tunnel, no web: search fails instead of going direct
- **Inside it:** SearXNG, our fetcher and the YaCy index share its network
- **Egress:** the host firewall allows only the WireGuard port out
- **Key:** needs its own key from the VPN provider, never the one of the download VPN
- **Status:** live with its own key
- **Exit check:** every 30 s · stops search when the exit is not the provider or is the home address

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [SearXNG](https://stack.holy-grail.ch/services/searxng) · [web-fetch](https://stack.holy-grail.ch/services/web-fetch) · [YaCy](https://stack.holy-grail.ch/services/yacy) · [Gluetun (downloads)](https://stack.holy-grail.ch/devops/gluetun)
