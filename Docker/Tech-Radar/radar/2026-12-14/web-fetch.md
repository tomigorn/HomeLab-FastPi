---
title: "web-fetch"
ring: learning
quadrant: services
tags: [ai-server, ai, dev]
---

Our own fetcher in Rust: asks SearXNG and loads the top pages, so Open WebUI never opens a result URL itself.
- **API:** search, load and scrub (cuts private details from any text), bearer key · a status page for monitoring
- **Law:** reads Swiss law live: federal, all cantons, city of Zurich · nothing stored
- **Limits:** 12 s, 2 MiB and 6000 characters per page · at most 5 results
- **Refuses:** only http and https, credentials in URLs, local names, non-public addresses (each DNS answer, redirect)
- **Exit check:** refuses while the VPN exit is not the provider (name with or without AS prefix) or is the home address
- **Logs:** counts only, never queries or URLs

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Rust](https://stack.holy-grail.ch/languages/rust) · [SearXNG](https://stack.holy-grail.ch/services/searxng) · [Web-VPN (gluetun for the AI)](https://stack.holy-grail.ch/devops/ai-web-vpn) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui)
