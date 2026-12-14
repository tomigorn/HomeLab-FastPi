---
title: "tower"
ring: production
quadrant: hardware
tags: [tower, device]
---

Unraid NAS that stores our files and runs Nextcloud.
- **Hardware:** Celeron N5105 · 16 GB RAM
- **Storage:** btrfs RAID1 pool of two SSDs · 6 TB HDD
- **Runs:** Unraid 7.3 · Nextcloud
- **Setup:** whole configuration kept in a repo (configuration-as-code)
- **Power:** sleeps when idle · wakes by Wake-on-LAN on the first request

**Links:** [Machines](https://specs.holy-grail.ch/#tower) · [Unraid](https://stack.holy-grail.ch/services/unraid) · [Nextcloud](https://stack.holy-grail.ch/services/nextcloud) · [Wake-on-LAN](https://stack.holy-grail.ch/devops/wake-on-lan)
