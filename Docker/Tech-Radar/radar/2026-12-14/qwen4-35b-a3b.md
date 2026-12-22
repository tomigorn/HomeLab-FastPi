---
title: "Qwen4-35B-A3B (main model)"
ring: production
quadrant: services
tags: [ai-server, ai, model]
---

Default model for chat and coding.

**At a glance**
- **Type:** mixture of experts, 35 B parameters, ~3 B active per token · Q4_K_XL quant (unsloth)
- **Features:** reads images · 3 chats of 64k context · a no-thinking alias shares the instance
- **Prompt cache:** second turn waits 0.7 s instead of 8.5 s
- **Speed:** writes 34 tok/s with 3 chats, 41 tok/s with MTP on one · reads 676–1160 tok/s
- **Quality:** HumanEval+ 89.6 % · Aider Polyglot 45.0 % (thinking capped at 8k), 18.3 % without
- **Memory:** ~10 of 12 GB VRAM · experts of 38 layers in RAM · 36 GB on disk

**Compared with Claude** (benchmarks as of Dec 2026)
- **Code, thinking on:** ≈ Claude 3.5 Sonnet (new), Oct 2024 (Aider 45.0 vs 51.6)
- **Without thinking:** ≈ GPT-4o, Nov 2024, below every Claude on the Aider board
- **Overall:** ≈ Claude Sonnet 5.5 at low effort (AA index 25 vs 26)
- **Today's best:** Sonnet 5.5 55, Opus 5.5 59 (AA index, max effort)
- **Cost per 1M (in / out):** ours ≈ CHF 0.02 / 0.5, electricity only · Alibaba's cloud CHF 0.05 / 0.31
- **Cloud per 1M (in / out):** Sonnet 5.5 CHF 1.74 / 8.71 · Opus 5.5 CHF 3.48 / 17.42

- ✅ **Good at:** small functions (HumanEval+ above o1-preview), chat, drafts, reading images
- ⚠️ **Weaker at:** multi-file edits, China topics (follows the official line in 4–5 of 7)

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Qwen4 Heretic (uncensored)](https://stack.holy-grail.ch/services/uncensored-heretic) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [Benchmarks (placement vs Claude)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#5-comparison-and-timeline) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
