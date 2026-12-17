---
title: "Web search on demand (privacy rules)"
ring: production
quadrant: services
tags: [ai-server, ai]
---

The model decides itself when a question needs the web; searches leave only through the Web-VPN.
- **Tool:** own `web_search` in Open WebUI · every search shown in the answer · nothing from the home IP · fails closed when the tunnel is down
- **Query rules:** general terms only · mail, phone, keys, addresses and measured health values stripped in code before the query leaves
- **Profiles:** standard and dmca (copyright-removed content only) · hard rule: sensitive topics always go to standard
- **Engines:** set in one config file · adding one is tested from the VPN exit first · no engine that needs an account or API key
- **Tested:** about 80 unit tests · network capture shows Open WebUI reaches only llama.cpp, web-fetch and the login

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [web-fetch](https://stack.holy-grail.ch/services/web-fetch) · [SearXNG](https://stack.holy-grail.ch/services/searxng) · [Web-VPN (gluetun for the AI)](https://stack.holy-grail.ch/devops/ai-web-vpn) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui)
