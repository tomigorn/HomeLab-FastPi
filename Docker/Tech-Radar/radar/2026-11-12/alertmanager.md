---
title: "Alertmanager and Telegram"
ring: production
quadrant: devops
tags: [monitoring, fastpi]
---

Sends alerts to Telegram.
- **Channels:** Telegram · critical alerts also by email
- **Quiet:** muted at night · daily and weekly digest
- **Dead-man's switch:** healthchecks.io fires when the monitoring itself stops
- **Resilience:** a direct alert path that does not depend on the web edge

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Prometheus](https://stack.holy-grail.ch/devops/prometheus) · [healthchecks.io](https://stack.holy-grail.ch/devops/healthchecks)
