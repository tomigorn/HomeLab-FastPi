---
title: "Qwen3.8-Flash-Next (precise planner)"
ring: production
quadrant: services
tags: [ai-server, ai, model]
---

Opt-in planner for Qwen4: plans the change, Qwen4 makes the edits.

**At a glance**
- **Result:** Aider Polyglot 58.0 % vs 42.0 % for Qwen4 alone on the same 50 tasks (+16 points)
- **Time:** 3.0× per task (855 s vs 288 s), so precise mode only, not the default
- **Model:** 125 B total, 6 B active · Q4_K_XL, 104 GB on disk · experts in RAM, no MTP
- **Speed:** writes 17.3 tok/s, reads 240 tok/s · loads in 106–117 s, then ~8 s from cache
- **Hardware:** fast only on 128 GB unified memory (108 tok/s on a Mac Studio M5 Ultra, community)

**Compared with Claude** (benchmarks as of Dec 2026)
- **Precise coding:** as strong as Claude 3.7 Sonnet from Feb 2025 (Aider coding test 58.0 % vs 60.4 %)
- **Vs today's best:** no own score; Qwen4 alone is 42 % of Opus 5.5, 45 % of Sonnet 5.5 (overall AI index)
- **Cost per 1M (in / out):** ours ≈ CHF 0.07 / 1.0, electricity only (est. from its speed)
- **Cloud per 1M (in / out):** Sonnet 5.5 CHF 1.74 / 8.71 · Opus 5.5 CHF 3.48 / 17.42

- ✅ **Good at:** planning a change before the edit, multi-step coding tasks
- ⚠️ **Weaker at:** speed (3× slower than Qwen4 alone), chat (not offered there)

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Laguna S 2.1](https://stack.holy-grail.ch/services/laguna-s) · [OpenCode, Continue, Cline, Aider](https://stack.holy-grail.ch/devops/ai-coding-clients) · [Benchmarks (Aider runs)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#32-aider-polyglot-subset-60-of-225-seed-42) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
