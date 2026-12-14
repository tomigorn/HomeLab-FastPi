---
title: "InfluxDB and Telegraf"
ring: production
quadrant: devops
tags: [fastpi, monitoring]
---

Time-series store for data that carries its own timestamps.
- **Runs on:** fastpi, next to Prometheus
- **Telegraf writes:** RAM per container · Pi hardware data
- **Also stored:** plug power (from Home Assistant) · usage per user (nightly collector)
- **Read by:** Grafana

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Prometheus](https://stack.holy-grail.ch/devops/prometheus) · [Grafana](https://stack.holy-grail.ch/devops/grafana) · [Home Assistant](https://stack.holy-grail.ch/services/home-assistant)
