---
title: "FlareSolverr"
ring: production
quadrant: services
tags: [beefy, media, security]
---

Proxy that gets indexers past browser challenges.
- **Runs on:** beefy · inside the VPN container
- **Image:** our own, rebuilt weekly with every Debian update, with tests and rollback
- **Why:** the upstream image shipped an old Chromium full of CVEs

**Links:** [Machines](https://specs.holy-grail.ch/#beefy) · [gluetun and ProtonVPN](https://stack.holy-grail.ch/devops/gluetun) · [Media automation](https://stack.holy-grail.ch/services/media-automation)
