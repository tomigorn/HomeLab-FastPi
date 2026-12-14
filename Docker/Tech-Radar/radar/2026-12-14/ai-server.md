---
title: "ai-server"
ring: production
quadrant: hardware
tags: [ai-server, ai, device]
---

Local LLM box for chat and coding, installed 2026-12-13: Ubuntu Server 26.04, Supermicro X10SRA-F, Xeon E5-2673 v4 (20 cores / 40 threads), 256 GB DDR4-2133 LRDIMM (8 modules, 4 channels), RTX 3060 12 GB.
Three SATA drives: 500 GB boot SSD, 1 TB models SSD, 2 TB bulk HDD. Gigabit network (an old cable had limited it to 100 Mb/s). Idle about 88 W, AI load 220 to 245 W at the wall.
Details and the live hardware sheet: Machines page (specs.holy-grail.ch); memory and speed split per model: see the llama.cpp item.
