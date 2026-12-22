---
title: "Laguna S 2.1 (planner, not adopted)"
ring: retired
quadrant: services
tags: [ai-server, ai, model]
---

Tested as planner for Qwen4, not adopted: Flash-Next planned better and ran faster.

**At a glance**
- **Result:** Aider Polyglot 35.9 % (14 of 39 tasks, stopped early) vs 66.7 % for Flash-Next
- **Speed:** writes 11.5 tok/s, reads 189 tok/s · 1046 s per task
- **Model:** 118 B total, 8 B active · Q4_K_XL, 69 GB on disk
- **Also not adopted:** Qwen4 Q6 as default (76 % prompt, 79 % writing speed of Q4, 49 GB)

**Compared with Claude** (benchmarks as of Dec 2026)
- **As planner:** weaker than Claude 3.5 Sonnet (new) from Oct 2024 (Aider coding test 35.9 % vs 51.6 %)
- **Vs today's best:** no own score; Qwen4 alone is 42 % of Opus 5.5, 45 % of Sonnet 5.5 (overall AI index)
- **Cost per 1M (in / out):** ours ≈ CHF 0.09 / 1.5, electricity only (est. from its speed)
- **Cloud per 1M (in / out):** Sonnet 5.5 CHF 1.74 / 8.71 · Opus 5.5 CHF 3.48 / 17.42

- ✅ **Good at:** nothing it did better than Flash-Next in our runs
- ⚠️ **Weaker at:** planning (35.9 % vs Qwen4 alone 51.3 % on the same 39 tasks), speed

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen3.8-Flash-Next (precise planner)](https://stack.holy-grail.ch/services/flash-next-planner) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Benchmarks](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
