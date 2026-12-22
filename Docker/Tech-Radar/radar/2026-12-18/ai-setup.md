---
title: "AI setup (chat, code, images)"
ring: production
quadrant: services
tags: [ai-server, ai, model]
---

Our own AI on ai-server: chat, coding help and images, private and free to use.

**At a glance**
- **Chat:** Qwen4-35B-A3B · answers in ~9 s · reads images
- **Code:** Qwen4 in Cline, OpenCode or Aider · precise mode with a planner model
- **Images:** FLUX.2 klein creates (25 s) · Qwen-Image-Edit changes photos (61 s)
- **Speed:** 34–41 tokens/s while writing · 3 chats at once
- **Power:** ~88 W idle · 205–225 W under load

**Compared with Claude** (benchmarks as of Dec 2026)
- **Chat and code:** as strong as Claude 3.5 Sonnet (new) from Oct 2024 (Aider coding test 45.0 % vs 51.6 %)
- **Precise mode:** as strong as Claude 3.7 Sonnet from Feb 2025 (Aider coding test 58.0 % vs 60.4 %)
- **Vs today's best:** 42 % of Opus 5.5, 45 % of Sonnet 5.5 (overall AI index 25 vs 59 / 55) · ~1¾–2 years behind
- **Cost per 1M (in / out):** ours ≈ CHF 0.02 / 0.5, electricity only · Qwen4 in Alibaba's cloud CHF 0.05 / 0.31
- **Cloud per 1M (in / out):** Sonnet 5.5 CHF 1.74 / 8.71 · Opus 5.5 CHF 3.48 / 17.42
- **Fixed costs:** power CHF ~5/month with auto-off, ~20/month always on (Claude Pro CHF ~17/month)

- ✅ **Good at:** everyday chat, drafts, private topics, small functions, pictures
- ⚠️ **Weaker at:** hard changes across many files, long tasks (about 2.5× slower than Claude)

**Links:** [Benchmarks (all results)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md) · [Placement vs Claude](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#5-comparison-and-timeline) · [AI chat guide](https://wiki.holy-grail.ch/ai/) · [Coding tools guide](https://wiki.holy-grail.ch/ai/coding/) · [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Qwen3.8-Flash-Next (precise planner)](https://stack.holy-grail.ch/services/flash-next-planner) · [OpenCode, Continue, Cline, Aider](https://stack.holy-grail.ch/devops/ai-coding-clients) · [Image generation (ComfyUI)](https://stack.holy-grail.ch/services/image-generation)
