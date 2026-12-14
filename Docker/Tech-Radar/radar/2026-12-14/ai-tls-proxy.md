---
title: "AI TLS proxy (own CA, mTLS)"
ring: production
quadrant: devops
tags: [ai-server, ai, security, network]
---

nginx on ai-server: no plaintext HTTP between fastpi and the AI box.
- **Setup:** nginx 1.31 (unprivileged, read-only) · TLS 1.3 only · client certificate required
- **CA:** our own (EC P-256), key stays on fastpi · Let's Encrypt avoided: the name is internal and a DNS token on ai-server could edit the whole zone
- **Ports:** one per backend (chat, llama router, GPU stats, Web-VPN status) · each client certificate may reach only its own paths
- **Clients:** Traefik (everything), the waker and the stats collector (health and metrics only)
- **Firewall:** the host accepts only fastpi on these ports

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Traefik](https://stack.holy-grail.ch/services/traefik) · [AI-Server-Waker](https://stack.holy-grail.ch/services/ai-server-waker)
