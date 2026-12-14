---
title: "AI-Server-Waker"
ring: learning
quadrant: services
tags: [fastpi, ai-server, ai]
---

Rust service on fastpi, copied from the Tower waker: wakes ai-server when a signed-in user opens the chat (Wake-on-LAN first, a smart-plug power cycle as fallback) and shows a wait page with the boot stages.
Built and tested (25 unit and 27 black-box tests); not yet switched on in front of the chat. An idle watcher on ai-server is meant to power it off after 30 minutes without use (still in dry-run).
