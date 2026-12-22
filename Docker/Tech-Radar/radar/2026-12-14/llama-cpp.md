---
title: "llama.cpp (server-cuda)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Inference server on ai-server: runs the local models behind an OpenAI-compatible API.
- **Setup:** CUDA image of llama.cpp v1.2.0 · router mode, one model on the GPU at a time
- **Access:** bearer key · only via the TLS proxy (client certificate)
- **Chats:** 3 in parallel, 64k each · RAM prompt cache 32 GiB
- **Model switch:** ~7 s while the files sit in the page cache
- **Speed tricks:** MoE experts split between GPU and RAM · 4096-token batches · MTP off (no fit with 3 slots)
- **Hardware use:** CUDA and Tensor cores (cuBLAS, FlashAttention) · the 28 RT cores are not used

**Details**

| What | Value |
|---|---|
| Generation | 34 tok/s live · 35.8 on one chat · 41 with MTP on one chat |
| Prompt | 680–1160 tok/s · 199–792 tok/s with 4096-token batches |
| v1.1.1 → v1.2.0 | generation 31.8 → 33.2 tok/s · prompt 884 → 919 tok/s |
| Uncensored model | prompt 970 tok/s · generation 34 tok/s |
| GPU memory | 360 GB/s (GDDR6, 12 GB) |
| System RAM | ~68 GB/s theoretical (DDR4-2133, 4 channels, 256 GB) |

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Qwen4 Heretic (uncensored)](https://stack.holy-grail.ch/services/uncensored-heretic) · [Benchmarks (resources)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#6-resources) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
