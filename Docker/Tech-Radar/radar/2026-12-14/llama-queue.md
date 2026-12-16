---
title: "Llama-Queue (fair queue)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Own Rust proxy in front of llama.cpp: decides who goes next on one GPU shared by several people and programs.
- **Per user:** round robin, least recently served first · at most 2 of the 3 slots per user while others wait
- **Priority:** chats and the coding API before background jobs · background never takes the last free slot, and stops as soon as a chat for another model waits
- **Model switch:** the loaded model keeps serving · a request that waited 5 min stops new admissions, running answers finish (never cut), then the longest-waiting model loads · no model starves
- **Tested:** uncensored answered after 306 s while 4 users kept the main model busy · 2 users alternate a b a b · a chat during 6 background streams starts after 0.0 s
- **Privacy:** user identity is a keyed hash in RAM, never logged · fails closed: queue down means no route to llama

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Usage pill](https://stack.holy-grail.ch/services/ai-usage-pill) · [Rust](https://stack.holy-grail.ch/languages/rust) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui)
