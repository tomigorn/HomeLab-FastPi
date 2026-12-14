---
title: "gluetun and ProtonVPN"
ring: production
quadrant: devops
tags: [fastpi, beefy, network, security]
---

VPN container that the download clients and indexers live inside.
- **Runs on:** fastpi and beefy · ProtonVPN over WireGuard
- **Kill switch:** its firewall cuts internet for them when the tunnel is down, never a leak
- **Port forwarding:** on fastpi a small Rust helper keeps qBittorrent's port on the forwarded VPN port

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Machines](https://specs.holy-grail.ch/#beefy) · [FlareSolverr](https://stack.holy-grail.ch/services/flaresolverr) · [WireGuard](https://stack.holy-grail.ch/services/wireguard)
