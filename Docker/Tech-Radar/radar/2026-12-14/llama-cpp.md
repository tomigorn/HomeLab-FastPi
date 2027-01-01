---
title: "Strata and llama.cpp"
ring: production
quadrant: services
tags: [ai-server, ai]
---

The two programs that run the language models on ai-server. Strata does the daily work, llama.cpp is the way back.
- **Strata v0.2.48:** Qwen4 and the uncensored model · keeps the most used model parts on the GPU (81 to 93 % hits)
- **llama.cpp v1.2.0:** the planner · takes over by itself for 30 min when Strata fails
- **Chats:** 3 in parallel, 64k each · context memory in 8 bits · one model on the GPU at a time
- **Model switch:** ~12 s (Strata), ~7 s (llama.cpp) while the files sit in the page cache
- **Strata's safety:** built from source · no internet · no root · conversations only in RAM (default would be the disk)
- **Strata's catch:** a young project that changes often, no outside security audit

**Details**

| Same Qwen4 file, RTX 3060 | llama.cpp | Strata |
|---|---|---|
| One chat writes | 31 tok/s | 75 tok/s |
| Three chats, each | 18 tok/s | 47 tok/s |
| Reads a 9k-token prompt | 787 tok/s | 1,473 tok/s |
| Five coding projects, hidden tests | 37 of 42 in 60 min | 40 and 38 of 42 in 22 and 24 min |
| Graphics memory in use | 9.7 of 12 GiB | 11.1 of 12 GiB |

| Hardware | Value |
|---|---|
| GPU memory | 360 GB/s (GDDR6, 12 GB) |
| System RAM | ~68 GB/s theoretical (DDR4-2133, 4 channels, 256 GB) |

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Qwen4 Heretic (uncensored)](https://stack.holy-grail.ch/services/uncensored-heretic) · [Llama-Queue](https://stack.holy-grail.ch/services/llama-queue) · [Benchmarks](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md) · [Strata's source](https://github.com/Niko1221/Strata) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
