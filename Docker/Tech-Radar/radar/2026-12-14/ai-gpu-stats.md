---
title: "AI stats (dcgm-exporter, Grafana)"
ring: production
quadrant: devops
tags: [ai-server, ai, monitoring]
---

Counts-only monitoring of the AI box, no chat text and no user names.
- **GPU:** NVIDIA dcgm-exporter on ai-server
- **Collector:** ai-stats on fastpi (Rust) pulls llama.cpp, GPU and Web-VPN status every 15 s through the TLS proxy
- **Dashboard:** Grafana "AI": tok/s per model, tokens per hour and day, model switches, VRAM, GPU load
- **Power:** wall power and Wh per 1000 tokens
- **Alerts:** Web-VPN exit on the home IP, Web-VPN down

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Grafana](https://stack.holy-grail.ch/devops/grafana) · [Prometheus](https://stack.holy-grail.ch/devops/prometheus) · [AI TLS proxy (own CA, mTLS)](https://stack.holy-grail.ch/devops/ai-tls-proxy) · [NVIDIA Container Toolkit](https://stack.holy-grail.ch/devops/nvidia-container-toolkit)
