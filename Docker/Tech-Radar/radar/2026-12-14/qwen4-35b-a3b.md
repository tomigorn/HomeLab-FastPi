---
title: "Qwen4-35B-A3B (main model)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Default model: mixture of experts (35 B parameters, about 3 B active per token), Q4_K_XL quant from unsloth, with vision (mmproj) and an MTP draft model for speculative decoding. 64k context.
Loaded at start; a no-thinking alias shares the same instance. About 41 tok/s generation; VRAM peak 11.1 GB of 12 GB, routed experts of 38 layers in RAM, 36 GB on disk.
