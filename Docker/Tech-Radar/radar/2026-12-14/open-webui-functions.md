---
title: "Open WebUI functions"
ring: production
quadrant: devops
tags: [ai-server, ai, dev]
---

Small Python functions that add what Open WebUI lacks.
- **answer_stats:** footer under each answer with total time, tok/s, prompt speed and cache (draft acceptance when the speed helper is on)
- **Keep and Release:** buttons on the uncensored model to pin a chat or let it expire
- **Purge timers:** uncensored chats vanish 7 days after the last message unless pinned · daily run
- **delete_watch:** a delete event triggers a cleanup of files, vectors and DB pages within 2 minutes
- **Checks:** a post-update script verifies the patched page markup after every image update

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [Qwen4 Heretic (uncensored)](https://stack.holy-grail.ch/services/uncensored-heretic) · [Python](https://stack.holy-grail.ch/languages/python)
