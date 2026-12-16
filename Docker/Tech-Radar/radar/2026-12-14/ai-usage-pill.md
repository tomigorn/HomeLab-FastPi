---
title: "Usage pill (AI-Status)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Own Rust service plus a small loader in Open WebUI: a pill at the top of every chat shows whether the AI is free or busy.
- **States:** free · busy (running, waiting) · benchmark running · switching model · own place in line and rough wait
- **Panel:** loaded model, GPU load, VRAM, CPU and RAM bars · checked against nvidia-smi within 5 %
- **Privacy:** no names, chats or prompts in the data · you see only your own place in line
- **Refresh:** every 5 s while the page is visible · shows "status unavailable" when the service is down, the chat keeps working
- **Access:** same login as Open WebUI · read-only on llama.cpp, never loads a model

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Llama-Queue (fair queue)](https://stack.holy-grail.ch/services/llama-queue) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [AI GPU stats](https://stack.holy-grail.ch/devops/ai-gpu-stats) · [Rust](https://stack.holy-grail.ch/languages/rust)
