---
title: "AI setup (chat, code, images)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

The local AI on ai-server in one place: which model does what, how it is served, and where it stands against Claude.
- **Chat:** Qwen4-35B-A3B (Q4, vision) in Open WebUI · thinking capped at 1,024 tokens, answers in about 9 s · HumanEval+ 89.6 % · uncensored Heretic variant on request · title helper Qwen3.5-2B on the CPU
- **Code:** everyday mode is Qwen4 alone through Cline, OpenCode or Aider (Aider Polyglot 45.0 %, thinking capped at 8k) · dual setup in precise mode: Flash-Next plans, Qwen4 makes the edits (58.0 % vs 42.0 % on the same 50 tasks, 3 times slower, opt-in only)
- **Images:** FLUX.2 klein 4B generates (25 s, 1.2 Wh) · Qwen-Image-Edit-2511 changes photos (61 s) · Chroma1-HD as switchable extra · one GPU job at a time, chat waits for the picture
- **Serving:** llama.cpp v1.2.0 in router mode, one model on the GPU at a time · 3 slots of 64k context · fair queue (Llama-Queue) in front · generation 34 tok/s live, 41 tok/s with MTP on one chat · prompt 680 to 1160 tok/s
- **Where it stands:** Qwen4 with thinking about Claude 3.5 Sonnet (new) · with Flash-Next as planner about Claude 3.7 Sonnet · overall intelligence about Claude Sonnet 5.5 at low effort (25 vs 55 at max effort) · hard multi-file work stays with Claude
- **Cost and power:** 86 to 88 W idle, 205 to 225 W under load, 7 W off · about 1.7 to 2.1 Wh per 1000 generated tokens · RTX 3060 12 GB with experts in 256 GB RAM

**Links:** [Benchmarks (all results)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md) · [Placement vs Claude](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#5-comparison-and-timeline) · [Aider Polyglot runs](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#32-aider-polyglot-subset-60-of-225-seed-42) · [AI chat guide](https://wiki.holy-grail.ch/ai/) · [Coding tools guide](https://wiki.holy-grail.ch/ai/coding/) · [Machines](https://specs.holy-grail.ch/#ai-server) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Qwen3.8-Flash-Next (precise planner)](https://stack.holy-grail.ch/services/flash-next-planner) · [OpenCode, Continue, Cline, Aider](https://stack.holy-grail.ch/devops/ai-coding-clients) · [Image generation (ComfyUI)](https://stack.holy-grail.ch/services/image-generation)
