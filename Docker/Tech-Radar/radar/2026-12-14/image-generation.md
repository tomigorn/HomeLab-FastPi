---
title: "Image generation (ComfyUI)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Describe a picture or upload a photo in the chat: a local model makes or changes it on the RTX 3060, owner only for now.
- **Models:** FLUX.2 klein 4B makes pictures (25 s, 1.2 Wh each) · Qwen-Image-Edit-2511 changes photos (61 s, 4.3 Wh) · Chroma1-HD installed as an option · switched with one command
- **Picked by:** a bake-off on the real card, same prompts and seed, owner chose from the samples
- **GPU sharing:** chat answers finish, llama unloads, ComfyUI runs, then frees the card before llama reloads · never both at once
- **Hard block:** minors in a sexual context and sexual or compromising pictures of real people refused in the queue before any job
- **Privacy:** ComfyUI on an internal network without a route out · pictures live in the encrypted chat volume and go with the chat
- **Power:** graphics card capped at 150 W

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Benchmarks](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md)
