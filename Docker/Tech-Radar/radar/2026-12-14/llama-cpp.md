---
title: "llama.cpp (server-cuda)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Inference server on ai-server: the CUDA image of llama.cpp in router mode, one model on the GPU at a time, OpenAI-compatible API behind a bearer key. A model switch takes about 7 s while the files sit in the page cache.
Speed tricks: MoE experts split between GPU and RAM (`n-cpu-moe`), 4096-token batches (prompt speed 199 to 792 tok/s) and MTP speculative decoding (generation 32 to 41 tok/s, about 70 % of drafts accepted).
LLM inference uses the CUDA and Tensor cores (cuBLAS, FlashAttention); the 28 RT cores of the card are not used.

| Memory | Speed |
|---|---|
| GPU 360 GB/s (GDDR6, 12 GB) | prompt 792 to 1160 tok/s, generation 41 tok/s with MTP (35.8 without) |
| System RAM about 68 GB/s (DDR4-2133, 4 channels, theoretical; 256 GB) | uncensored model: prompt 970, generation 34 tok/s |

Resource split of the main model (measured): VRAM peak 11.1 GB of 12 GB (attention, shared experts, 10 of 48 layers of routed experts, KV cache q8_0 at 64k context, MTP draft); RAM: the routed experts of 38 layers, memory-mapped (process 33.8 GB); 20 of 20 threads; 36 GB on disk.
Full per-model table: ai-server README, section "Resource split".
