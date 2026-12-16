---
title: "llama.cpp (server-cuda)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Inference server on ai-server: runs the local models behind an OpenAI-compatible API.
- **Setup:** CUDA image of llama.cpp in router mode · one model on the GPU at a time · bearer key required · reached only through the TLS proxy (client certificate)
- **Model switch:** about 7 s while the files sit in the page cache · 3 parallel chats of 64k, RAM prompt cache 32 GiB
- **Speed tricks:** MoE experts split between GPU and RAM · 4096-token batches (prompt 199 to 792 tok/s) · MTP speculative decoding (generation 32 to 41 tok/s, about 70 % of drafts accepted)
- **Hardware use:** CUDA and Tensor cores (cuBLAS, FlashAttention) · the 28 RT cores are not used
- **GPU memory:** 360 GB/s (GDDR6, 12 GB) · prompt 792 to 1160 tok/s, generation 41 tok/s with MTP (35.8 without)
- **System RAM:** about 68 GB/s theoretical (DDR4-2133, 4 channels, 256 GB) · uncensored model: prompt 970, generation 34 tok/s

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [AI TLS proxy](https://stack.holy-grail.ch/devops/ai-tls-proxy) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Qwen4 Heretic (uncensored)](https://stack.holy-grail.ch/services/uncensored-heretic) · [NVIDIA Container Toolkit](https://stack.holy-grail.ch/devops/nvidia-container-toolkit)
