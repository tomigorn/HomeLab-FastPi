---
groups: [ai-users]
---
# AI chat

**Address:** `https://ai.holy-grail.ch`

Our own AI, like ChatGPT, but it runs **on a machine at home**. No AI company sees what you type. Only a few people have access: if you can read this page, you are one of them.

## What it is

| | |
|---|---|
| Model | **Qwen4** (35B, made by Alibaba), runs on one graphics card at home |
| Speed | about **40 words per second** when it writes; it reads long texts fast (a 30-page document in under a minute) |
| Memory per chat | about **64,000 tokens** (roughly 45,000 words or 100 pages). Longer chats forget the beginning: start a new chat |
| Thinking | it **thinks first**, then answers. The thinking is shown folded above the answer |
| Internet | **none**: no web search, no news. Its knowledge stops at its training date |
| One at a time | one graphics card: if someone else is getting an answer, yours starts right after |

## Good at, bad at

| Good at | Not good at |
|---|---|
| Writing, rewriting, translating, summarising | Today's news, prices, opening hours (no internet) |
| Explaining code, writing code, finding bugs | Exact numbers and calculations: check them |
| Reading images, screenshots, PDFs and text files | Very long documents (over ~100 pages): split them |
| Brainstorming, explaining a topic step by step | Facts it is unsure about: it can invent things confidently |

!!! warning "China topics"
    The model is made in China. On Chinese politics (Taiwan, Tiananmen, Xinjiang, criticism of the government) it often refuses or gives the official Chinese line. For those topics, use another source.

An uncensored variant exists for the admin only; you won't see it in the model list.

## First login

1. Open `https://ai.holy-grail.ch`.
2. Log in with **Holy Grail** (if you aren't already).
3. If the chat app shows **Continue with Holy Grail**, press it. Your chat account is created on the first login.
4. Type your question at the bottom and press Enter.

!!! note "Coming soon: the AI sleeps"
    The AI machine will switch itself off when nobody uses it, to save power. Opening the address then shows a waiting page; the first answer takes **about 4 minutes**. Leave the page open: the chat opens by itself.

## Next

| Page | What |
|---|---|
| [Using the chat](chat.md) | new chat, temporary chat, files and images, deleting |
| [Privacy](privacy.md) | who can see what |
| [Coding tools](coding.md) | VS Code, OpenCode, Aider |
| [AI: problems](help.md) | it doesn't load, slow, errors |
