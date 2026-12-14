---
title: "AI-Server-Waker"
ring: production
quadrant: services
tags: [fastpi, ai-server, ai]
---

Wakes ai-server when a signed-in user opens the chat, and shows a wait page with the boot stages.
- **Runs on:** fastpi, Rust service copied from the Tower waker
- **Wakes by:** Wake-on-LAN first · smart-plug power cycle as fallback
- **Status:** live in front of the chat (wake gate on the route) · 25 unit and 27 black-box tests
- **Idle watcher:** on ai-server, powers it off after 30 minutes without use · still in dry-run, logs only
- **Link to ai-server:** talks to the TLS proxy with its own client certificate

**Links:** [Machines](https://specs.holy-grail.ch/#fastpi) · [Machines: ai-server](https://specs.holy-grail.ch/#ai-server) · [Beefy and Tower wakers](https://stack.holy-grail.ch/services/waker) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui)
