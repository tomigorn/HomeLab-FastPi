---
title: "YaCy (private index)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Our own search index for niche results (Swiss law and tax, homelab and AI docs) that big engines rank low.
- **Mode:** private Robinson peer · no peer-to-peer, no index sharing, no remote crawl
- **Data:** on the encrypted bulk disk · the container fails while the disk is locked
- **Crawl:** per seed with depth and page limits · robots.txt always · at most 60 pages a minute · monthly timer
- **Network:** crawls only through the Web-VPN tunnel
- **Status:** live, crawling through the tunnel · monthly recrawl

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [SearXNG](https://stack.holy-grail.ch/services/searxng) · [Web-VPN (gluetun for the AI)](https://stack.holy-grail.ch/devops/ai-web-vpn) · [Tang, Clevis and LUKS2](https://stack.holy-grail.ch/devops/tang-luks)
