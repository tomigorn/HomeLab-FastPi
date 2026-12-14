---
title: "Prometheus"
ring: production
quadrant: devops
tags: [monitoring, fastpi]
---

Metrics store for monitoring.
- **Runs on:** fastpi
- **Scrapes:** fastpi's exporters · the edge services
- **Probes:** the public routes · beefy · tower
- **Sleeping hosts:** beefy's own metrics and the security checks arrive as files, so nothing is woken for a scrape

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Grafana](https://stack.holy-grail.ch/devops/grafana) · [Alertmanager and Telegram](https://stack.holy-grail.ch/devops/alertmanager)
