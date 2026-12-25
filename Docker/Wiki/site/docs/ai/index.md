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
| Speed | about **25 words per second** when it writes; it reads long texts fast (a 30-page document in under a minute) |
| Memory per chat | about **64,000 tokens** (roughly 45,000 words or 100 pages). Longer chats forget the beginning: start a new chat |
| Thinking | it **thinks first**, then answers. The thinking is shown folded above the answer |
| Internet | it **searches the web by itself** when a question needs current facts (only through a VPN, see [Using the chat](chat.md#web-search)). Its own knowledge stops at its training date |
| Shared | one graphics card, **3 answers at the same time**: when more people ask, a queue lets everyone take turns |

## Good at, bad at

| Good at | Not good at |
|---|---|
| Writing, rewriting, translating, summarising | Today's news, prices, opening hours: it can search, but check the sources |
| Explaining code, writing code, finding bugs | Exact numbers and calculations: check them |
| Making pictures and changing your photos, just by asking | Pictures take 1 to 3 minutes |
| Reading images, screenshots, PDFs and text files | Very long documents (over ~100 pages): split them |
| Brainstorming, explaining a topic step by step | Facts it is unsure about: it can invent things confidently |

!!! warning "China topics"
    The model is made in China. On Chinese politics (Taiwan, Tiananmen, Xinjiang, criticism of the government) it often refuses or gives the official Chinese line. For those topics, use another source.

An uncensored variant is in the model list, marked **⚠️ UNCENSORED** and deleted after 7 days unless you keep it: see [Using the chat](chat.md#uncensored-model).

## First login

1. Open `https://ai.holy-grail.ch`.
2. Log in with **Holy Grail**: username (or e-mail) and password.
3. It asks for a **6-digit code**: open your authenticator app (the one you set up when you joined Holy Grail), type the code for Holy Grail, press **Continue**.
4. If the chat app shows **Continue with Holy Grail**, press it. Your chat account is created on the first login.
5. Type your question at the bottom and press Enter.

!!! info "The code, every 14 days"
    The AI asks for the code from your authenticator app (or your passkey, if you have one) **even when you are already logged in to another Holy Grail page**, and again after **14 days** on the same device. That protects your chats if someone gets hold of your laptop or your password.

    - Code refused? Wait for the next code in the app (they change every 30 s) and try once more. After **5 wrong tries** the login is blocked for a day: then message Tom.
    - No authenticator app yet, or a new phone? Message Tom; he resets it, and at your next login you scan a QR code with an authenticator app (e.g. Google Authenticator, Microsoft Authenticator, 2FAS). Type the code it shows, then the AI asks for one more code: wait for the next code in the app and type that one.

!!! note "Coming soon: the AI sleeps"
    The AI machine will switch itself off when nobody uses it, to save power. Opening the address then shows a waiting page; the first answer takes **about 4 minutes**. Leave the page open: the chat opens by itself.

## Next

| Page | What |
|---|---|
| [Using the chat](chat.md) | new chat, temporary chat, files and images, deleting |
| [Privacy](privacy.md) | who can see what |
| [Coding tools](coding.md) | VS Code, OpenCode, Aider |
| [AI: problems](help.md) | it doesn't load, slow, errors |
