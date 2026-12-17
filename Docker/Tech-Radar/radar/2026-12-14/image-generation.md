---
title: "Image generation (ComfyUI)"
ring: learning
quadrant: services
tags: [ai-server, ai]
---

In progress, paused: describe or edit an image in the chat, made locally on the RTX 3060. Built and tested, not live for users.
- **Candidates:** FLUX.2 klein 4B (generate and edit) · Chroma1-HD (generate) · Qwen-Image-Edit-2511 (edit)
- **State:** models downloaded (57 GB on the models SSD) · container, queue gate and chat actions built · first bake-off interrupted by a hard reset of the machine, no pick yet
- **Research:** FLUX.2 klein 4B about 6.7 s per 1024² image on a 3060 (public number, not yet measured here)
- **GPU sharing:** chat answers finish, llama unloads, ComfyUI runs, llama reloads · never both at once
- **Privacy:** no internet for the container · images live in the encrypted chat volume

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Benchmarks](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md)
