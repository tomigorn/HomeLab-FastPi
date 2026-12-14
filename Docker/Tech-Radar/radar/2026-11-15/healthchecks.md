---
title: "healthchecks.io"
ring: production
quadrant: devops
tags: [monitoring, fastpi]
---

Outside watchdog that alerts when our monitoring itself goes silent.
- **How:** Alertmanager pings it every few minutes
- **Alerts when:** the pings stop (fastpi down, no internet, monitoring hung)
- **Alert by:** Telegram · email, sent from outside our network
- **Watches:** fastpi

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Alertmanager and Telegram](https://stack.holy-grail.ch/devops/alertmanager)
