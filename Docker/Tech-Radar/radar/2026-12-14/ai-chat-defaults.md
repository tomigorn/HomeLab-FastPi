---
title: "Chat hooks, skills and thinking budgets"
ring: production
quadrant: devops
tags: [ai-server, ai, dev]
---

Defaults of the Open WebUI chat: quick answers, tools when needed, bigger coding work pointed to the coding tools.
- **Thinking budget:** chat capped at 1,024 tokens (measured: all four budgets 1,024 to 8,192 gave 20/20 HumanEval+ and about 9 s to the full answer) · Deep and Code entries use 8,192
- **Code hint:** a filter spots bigger coding tasks and adds a pointer to VS Code, OpenCode or precise mode · small code questions are answered in the chat
- **Tool privacy filter:** removes mail, phone, IBAN, keys, addresses and health values from every tool argument before it leaves
- **Skills:** four short ones (web research, explain and learn, writing and email, code helper) · few on purpose, a 35 B model follows short instructions better
- **Tools:** web search, link reader, date and time, calculator

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [Open WebUI](https://stack.holy-grail.ch/services/open-webui) · [Open WebUI functions](https://stack.holy-grail.ch/devops/open-webui-functions) · [Web search on demand](https://stack.holy-grail.ch/services/ai-web-search) · [Qwen4-35B-A3B (main model)](https://stack.holy-grail.ch/services/qwen4-35b-a3b) · [Benchmarks (thinking budgets)](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/benchmarks.md#27-thinking-budgets) · [AI setup (chat, code, images)](https://stack.holy-grail.ch/services/ai-setup)
