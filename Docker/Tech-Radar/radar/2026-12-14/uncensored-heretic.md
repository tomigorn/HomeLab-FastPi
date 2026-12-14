---
title: "Qwen4 Heretic (uncensored)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

Uncensored variant of the main model (Heretic v3, same quant): only 44 dense tensors edited, so the main model's settings and MTP draft fit. Card figures: refusals 206/208 down to 2/208, MMLU minus 0.07 points.
Admin-only in Open WebUI. Same layout and VRAM peak (11.1 GB) as the main model; 970 tok/s prompt, 33 to 34 tok/s generation. Shares two files with the main model on disk (hardlinks).
