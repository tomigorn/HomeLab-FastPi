---
title: "Qwen4 Heretic (uncensored)"
ring: production
quadrant: services
tags: [ai-server, ai, model]
---

Uncensored variant of the main model, for every chat user, with warnings.

**At a glance**
- **Made by:** Heretic v3, same quant · only 44 dense tensors edited, the main model's settings fit
- **Card figures:** refusals 206/208 down to 2/208 · MMLU minus 0.07 points
- **Access:** every chat user · warning in the name, a banner and a box under every answer
- **Retention:** chats deleted 7 days after the last message unless kept
- **Speed:** reads 970 tok/s · writes 33–34 tok/s
- **Memory:** same layout and VRAM peak (11.1 GB) as the main model · shares two files on disk

**Compared with Claude** (benchmarks as of Dec 2026)
- **Code and chat:** as strong as Claude 3.5 Sonnet (new) from Oct 2024 (main model on Aider 45.0 % vs 51.6 %)
- **Vs today's best:** like the main model, 42 % of Opus 5.5, 45 % of Sonnet 5.5 (overall AI index)
- **Cost per 1M (in / out):** ours ≈ CHF 0.02 / 0.5, electricity only, same as the main model
- **Cloud per 1M (in / out):** Sonnet 5.5 CHF 1.74 / 8.71 · Opus 5.5 CHF 3.48 / 17.42

- ✅ **Good at:** questions the main model refuses or slants (China: 13 of 14 answered)
- ⚠️ **Weaker at:** facts on those topics (invents details), answers clearly harmful requests too

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [Benchmarks (refusals)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#33-censorship-and-refusals)
