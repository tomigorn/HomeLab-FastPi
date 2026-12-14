---
title: "Wake-on-LAN"
ring: production
quadrant: devops
tags: [fastpi, beefy, tower, network]
---

Lets beefy and tower sleep when idle and wakes them when someone needs them.
- **Idle power-off:** beefy after 15 min · tower after 30 min
- **Wake:** fastpi sends a magic packet when a request arrives
- **Wait page:** shows how long the wake has taken
- **Failed wake:** for beefy, a failed signed-in wake triggers a power-cycle and an alert
- **Why:** fastpi is always on, the heavy storage and media hosts only run when used

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Waiting page](https://wiki.holy-grail.ch/apps/waiting/) · [Beefy and Tower wakers](https://stack.holy-grail.ch/services/waker) · [Night schedule](https://stack.holy-grail.ch/devops/night-schedule)
