---
title: "Image generation (ComfyUI)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Ask for a picture or upload a photo in the chat: local models make or change it on the RTX 3060.
- **How:** the assistant calls the picture tool by itself · no buttons, no prompts to edit · changes by asking
- **Photos:** up to 3 uploads in one change · the assistant looks at them and decides which one is changed
- **Real things:** finds photos on the web through the VPN and uses them as reference · source shown
- **Swapping a person:** the chat model finds them, SAM 3.1 draws the outline, only that gap is painted · everybody else stays pixel for pixel
- **Check:** compares before and after a change, paints once more, then says so when it did not work
- **Safety check:** before every picture · no answer = no picture
- **GPU sharing:** answer pauses, llama unloads, ComfyUI runs, llama reloads · never both · card 150 W cap

**Details**

| Model | Use | Time | Energy |
|---|---|---|---|
| Z-Image-Turbo 6B | makes pictures | 45 to 80 s | – |
| Qwen-Image-Edit-2511 | changes photos, combines up to 3 | 92 s, 135 s with a second photo | – |
| SAM 3.1 | outlines the person or thing that is swapped | 3 s | – |
| FLUX.2 klein 4B | whole-picture looks (oil painting, night) | 36 s | 1.3 Wh |

ComfyUI's own copies and job history are removed every minute once idle.

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Benchmarks (image bake-off)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#9-image-generation) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
