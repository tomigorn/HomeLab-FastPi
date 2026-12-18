---
title: "Qwen3.8-Flash-Next (precise planner)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Opt-in planner for Qwen4: plans the change, Qwen4 makes the edits.
- **Result:** Aider Polyglot 58.0 % (50 of 60 tasks) vs 42.0 % for Qwen4 alone on the same 50 tasks, +16 points
- **Cost:** 3.0 times the time per task (855 s vs 288 s), so precise mode only, not the default
- **Model:** 125 B total, 6 B active · Q4_K_XL, 104 GB on disk · experts in RAM, no MTP
- **Speed:** generation 17.3 tok/s, prompt 240 tok/s · first load 106 to 117 s, then about 8 s from the page cache
- **Hardware:** only the 128 GB unified-memory machines would make it fast (108 tok/s on a Mac Studio M5 Ultra, community number)

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Laguna S 2.1](https://stack.holy-grail.ch/services/laguna-s) · [OpenCode, Continue, Cline, Aider](https://stack.holy-grail.ch/devops/ai-coding-clients) · [Benchmarks (Aider runs)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#32-aider-polyglot-subset-60-of-225-seed-42) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
