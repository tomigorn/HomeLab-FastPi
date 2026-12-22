---
title: "ai-server"
ring: production
quadrant: hardware
tags: [ai-server, ai, device]
---

Local AI box: chat and coding with our own models.
- **Board and CPU:** Supermicro X10SRA-F · Xeon E5-2673 v4 (20 cores, 40 threads) · RTX 3060 12 GB
- **Memory:** 256 GB DDR4-2133 LRDIMM RAM (8 modules, 4 channels)
- **Drives:** 500 GB boot SSD · 1 TB SSD for models · 2 TB WD HDD for bulk data (LUKS2 encrypted)
- **Encryption:** chat volume and bulk disk unlock at boot through Tang on fastpi, only inside the LAN
- **Roles:** LLM host (3 chats, fair queue, CPU title helper) · Web-VPN (search via tunnel) · TLS proxy for fastpi
- **System and power:** Ubuntu Server 26.04 · 1 Gbit · 86–88 W idle, 205–225 W under AI load (wall) · 7 W off

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [AI chat guide](https://wiki.holy-grail.ch/ai/) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [Tang, Clevis and LUKS2](https://stack.holy-grail.ch/devops/tang-luks) · [AI TLS proxy](https://stack.holy-grail.ch/devops/ai-tls-proxy)
