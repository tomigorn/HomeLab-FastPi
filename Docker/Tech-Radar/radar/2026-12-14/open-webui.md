---
title: "Open WebUI"
ring: production
quadrant: services
tags: [ai-server, ai, sso]
---

Chat page for the local models.
- **Address:** ai.holy-grail.ch
- **Login:** Holy Grail login (OIDC) · group ai-users for users, ai-admins for admins
- **Privacy:** admins cannot read or export other users' chats · chats live in an encrypted volume
- **Path:** direct HTTPS on the home IP, no Cloudflare · own login outpost
- **Extras:** own functions show speed under each answer and let uncensored chats expire after 7 days unless kept
- **Uncensored model:** no grants, so only admins see it

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [AI chat guide](https://wiki.holy-grail.ch/ai/) · [llama.cpp (server-cuda)](https://stack.holy-grail.ch/services/llama-cpp) · [Open WebUI functions](https://stack.holy-grail.ch/devops/open-webui-functions) · [AI direct HTTPS](https://stack.holy-grail.ch/services/ai-direct-https)
