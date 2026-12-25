---
groups: [ai-users]
---
# AI: problems

| What you see | Why | What to do |
|---|---|---|
| **Bad Gateway** or the page doesn't load | the AI machine is off | ask the admin to switch it on |
| Waiting page | the AI was asleep and is starting | wait, about **3 minutes**; the chat opens by itself |
| First answer takes long | the model is loading, or someone else is getting an answer | wait a minute; the next answers are quick |
| Answer stops mid-sentence or forgets the start | the chat is too long (over ~64k tokens) | start a **New Chat**, paste only what matters |
| No model in the model list | the chat app can't reach the model | reload the page after a minute; still empty: tell the admin |
| Coding tool: **401** / "unauthorized" | wrong or missing API key | check the key and the variable name (`LLAMA_API_KEY`); no key: ask the admin |
| Coding tool: timeout / "connection refused" | not on our home network or VPN, or the AI is off | connect the VPN; open `https://ai.holy-grail.ch` once to check it is up |
| Coding tool: model list empty or "model not found" | wrong model name | use exactly `coding-auto` (or `qwen4-35b-a3b`, `qwen4-35b-a3b-nothink`) |
| Odd or wrong answer | the model guessed | new chat, ask more precisely, check facts elsewhere |

Something else: tell the admin what you did, what you saw and the time.
