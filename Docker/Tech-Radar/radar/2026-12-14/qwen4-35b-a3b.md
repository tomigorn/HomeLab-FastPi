---
title: "Qwen4-35B-A3B (main model)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Default model for chat and coding.
- **Type:** mixture of experts, 35 B parameters, about 3 B active per token · Q4_K_XL quant from unsloth
- **Features:** vision (mmproj) · MTP draft model for speculative decoding · 64k context
- **Loading:** loaded at start · a no-thinking alias shares the same instance
- **Speed:** about 41 tok/s generation
- **Memory:** VRAM peak 11.1 GB of 12 GB · routed experts of 38 layers in RAM · 36 GB on disk

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Qwen4 Heretic (uncensored)](https://stack.holy-grail.ch/services/uncensored-heretic) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui)
