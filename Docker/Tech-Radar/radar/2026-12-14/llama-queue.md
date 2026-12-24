---
title: "Llama-Queue (fair queue)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Own Rust proxy in front of llama.cpp: decides who goes next on one GPU shared by several people and programs.
- **Per user:** round robin, least recently served first · at most 2 of the 3 slots per user while others wait
- **Background jobs:** after chats and the coding API · never the last free slot · stop when another model's chat waits
- **Model switch:** loaded model keeps serving · a request waiting 5 min stops new admissions · no model starves
- **Switch order:** running answers finish (never cut), then the longest-waiting model loads
- **`coding-auto`:** one model name for coding tools · sorts each task in 1 s (44 of 46 right) · hard ones get one plan from Flash-Next, Qwen4 builds · only when nobody else used the AI for 10 min
- **Privacy:** user identity is a keyed hash in RAM, never logged
- **Fails closed:** queue down means no route to llama

**Details**

| Test | Result |
|---|---|
| Uncensored model while 4 users keep the main model busy | answered after 306 s |
| 2 users at once | alternate a b a b |
| A chat during 6 background streams | starts after 0.0 s |

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Usage pill](https://stack.holy-grail.ch/services/ai-usage-pill) · [Rust](https://stack.holy-grail.ch/languages/rust) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui)
