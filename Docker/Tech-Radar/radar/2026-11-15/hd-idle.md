---
title: "hd-idle"
ring: production
quadrant: devops
tags: [beefy]
---

Spins down beefy's big hard disk when it is not used.
- **Disk:** 30 TB HDD on beefy
- **Spin-down:** after 20 min without I/O
- **Logging:** spin-ups are logged without waking the disk · counted in the daily digest

**Links:** [Machines](https://specs.holy-grail.ch/#beefy) · [mergerfs](https://stack.holy-grail.ch/devops/mergerfs) · [Night schedule](https://stack.holy-grail.ch/devops/night-schedule)
