---
title: "llama.cpp (server-cuda)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Inference server on ai-server: runs the local models behind an OpenAI-compatible API.
- **Setup:** CUDA image of llama.cpp v1.2.0 (vs v1.1.1: live generation 31.8 → 33.2 tok/s, prompt 884 → 919) in router mode · one model on the GPU at a time · bearer key required · reached only through the TLS proxy (client certificate)
- **Model switch:** about 7 s while the files sit in the page cache · 3 parallel chats of 64k, RAM prompt cache 32 GiB
- **Speed tricks:** MoE experts split between GPU and RAM · 4096-token batches (prompt 199 to 792 tok/s) · MTP speculative decoding gave 41 tok/s on one chat but does not fit with 3 slots, so it is off
- **Hardware use:** CUDA and Tensor cores (cuBLAS, FlashAttention) · the 28 RT cores are not used
- **GPU memory:** 360 GB/s (GDDR6, 12 GB) · prompt 680 to 1160 tok/s, generation 34 tok/s live (35.8 on one chat without MTP)
- **System RAM:** about 68 GB/s theoretical (DDR4-2133, 4 channels, 256 GB) · uncensored model: prompt 970, generation 34 tok/s

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Qwen4 Heretic (uncensored)](https://stack.holy-grail.ch/services/uncensored-heretic) · [Benchmarks (resources)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#6-resources) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
