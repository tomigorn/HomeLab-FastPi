---
title: "Image generation (ComfyUI)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Describe a picture or upload a photo in the chat: a local model makes or changes it on the RTX 3060, owner only for now.
- **Choice:** owner picked from bake-off samples on the real card · chat AI picks per picture, defaults by one command
- **Prompting:** a guide per model in the chat AI's instructions · optional automatic Improve rounds
- **Improve:** 🔁 chat AI scores the picture (request, plausibility, AI giveaways), below 9/10 better prompt, new picture
- **GPU sharing:** answer ends, llama unloads, ComfyUI runs, frees the card, llama reloads · never both · card 150 W cap
- **Hard block:** minors in sexual context, sexual or compromising pictures of real people: refused in queue pre-job
- **Privacy:** internal network, no route out · pictures live with the chat (encrypted) · ComfyUI copies wiped when idle

**Details**

| Model | Use | Time | Energy |
|---|---|---|---|
| FLUX.2 klein 4B | makes pictures | 25 s | 1.2 Wh |
| Qwen-Image-Edit-2511 | changes photos | 61 s | 4.3 Wh |
| Chroma1-HD | what FLUX cannot | 163 s | – |

ComfyUI's own copies and job history are removed every minute once idle.

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Benchmarks (image bake-off)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#9-image-generation) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
