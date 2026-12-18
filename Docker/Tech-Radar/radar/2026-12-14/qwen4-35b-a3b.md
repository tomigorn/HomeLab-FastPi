---
title: "Qwen4-35B-A3B (main model)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Default model for chat and coding.
- **Type:** mixture of experts, 35 B parameters, about 3 B active per token · Q4_K_XL quant from unsloth
- **Features:** vision (mmproj) · 3 slots of 64k context · RAM prompt cache (second turn waits 0.7 s instead of 8.5 s) · a no-thinking alias shares the instance
- **Speed:** generation 34 tok/s live with 3 chats at once · 41 tok/s with MTP on one chat · prompt 676 to 1160 tok/s
- **Quality:** HumanEval+ 89.6 % (full set) · Aider Polyglot 45.0 % with thinking capped at 8k, 18.3 % without
- **Memory:** VRAM about 10 GB of 12 GB live · routed experts of 38 layers in RAM · 36 GB on disk

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Qwen4 Heretic (uncensored)](https://stack.holy-grail.ch/services/uncensored-heretic) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [Benchmarks (placement vs Claude)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#5-comparison-and-timeline) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
