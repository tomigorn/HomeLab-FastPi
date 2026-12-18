---
title: "Image generation (ComfyUI)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Describe a picture or upload a photo in the chat: a local model makes or changes it on the RTX 3060, owner only for now.
- **Models:** FLUX.2 klein 4B makes pictures (25 s, 1.2 Wh each) · Qwen-Image-Edit-2511 changes photos (61 s, 4.3 Wh) · Chroma1-HD (163 s) for what FLUX cannot · the chat AI picks the model per picture, defaults set with one command · picked by a bake-off on the real card, owner chose from the samples
- **Prompting and Improve:** a guide per model in the chat AI's instructions · 🔁 the chat AI looks at the picture, scores it against a checklist (request, plausibility, AI giveaways) and below 9/10 writes a better prompt and makes one new picture · optional automatic rounds
- **GPU sharing:** chat answers finish, llama unloads, ComfyUI runs, then frees the card before llama reloads · never both at once · card capped at 150 W
- **Hard block:** minors in a sexual context and sexual or compromising pictures of real people refused in the queue before any job
- **Privacy:** ComfyUI on an internal network without a route out · pictures live in the encrypted chat volume and go with the chat · ComfyUI's own copies and job history removed every minute once idle

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Benchmarks (image bake-off)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#9-image-generation) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
