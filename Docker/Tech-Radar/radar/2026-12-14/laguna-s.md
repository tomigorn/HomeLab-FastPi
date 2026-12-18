---
title: "Laguna S 2.1 (planner, not adopted)"
ring: retired
quadrant: services
tags: [ai-server, ai]
---

Tested as planner for Qwen4, not adopted: Flash-Next planned better and ran faster.
- **Result:** Aider Polyglot 35.9 % (14 of 39 tasks, stopped early) vs 66.7 % for Flash-Next on the same 39 tasks
- **Speed:** generation 11.5 tok/s, prompt 189 tok/s · 1046 s per task
- **Model:** 118 B total, 8 B active · Q4_K_XL, 69 GB on disk
- **Also not adopted:** Q6 quant of Qwen4 as default (76 % prompt and 79 % generation speed of Q4, 49 GB)

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen3.8-Flash-Next (precise planner)](https://stack.holy-grail.ch/services/flash-next-planner) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Benchmarks](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
