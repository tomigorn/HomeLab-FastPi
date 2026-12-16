---
groups: [ai-users]
---
# Using the chat

## The basics

| Want | Do |
|---|---|
| New topic | **New Chat** at the top left. One topic per chat: answers get better and faster |
| Pick the model | the model name at the top of a new chat. **Qwen4** is the default; others may be there for testing |
| Chat that is **not saved** | **Temporary Chat** button (dotted chat bubble) at the top of a new chat, or type `/temporary` |
| Always temporary | profile picture → **Settings** → **Preferences** → **Temporary Chat by Default** |
| Attach a file or image | **+** in the message box, or drag it in, or paste a screenshot |
| Stop a long answer | the stop button where the send button was |
| Find an old chat | the list on the left, or search at the top of it |
| Delete a chat | in the left list, **⋯** next to the chat → **Delete**. **Final**: gone from the server within 2 minutes, with its files. No trash, no undo |
| Keep a chat at the top | **⋯** → **Pin**. **⋯** → **Unpin** to undo |
| Archive a chat | **⋯** → **Archive**: only hides it from the list (profile picture → **Settings** → **Archived Chats**). It is not deleted, and not protected either |

## Uncensored model

**Qwen4 35B uncensored** is the same model with its refusals removed: it answers almost anything, also harmful, illegal or offensive requests, and does not warn you. Same speed and knowledge as the default.

!!! warning "Deleted after 7 days, unless kept"
    Always visible in every uncensored chat: the model name in the header starts with **⚠️ UNCENSORED** and shows the 7 days, a red warning icon, a **red box** under every answer (not kept) or an **amber box** (kept, see below), and a yellow warning banner at the top of the new-chat page (no close button). None of it can be switched off.

    Every chat that used the uncensored model (even one answer) is **deleted permanently 7 days after its last message**, with its files. No recovery, not even by the admin.

| Want | Do |
|---|---|
| Keep an uncensored chat | **📌 Keep** (small button under an answer; hover shows the name). The chat is never deleted automatically: the box under every answer turns **amber** at once and a blue line under that answer says "📌 Kept on <date, time> — this chat will NOT be deleted automatically." The chat shows under **Pinned** in the left list (reload the page if it does not show at once). Only the button that fits is shown: a kept chat shows 🗑️ Release, a chat that is not kept shows 📌 Keep |
| Which box means what | **Red** "UNCENSORED: this chat is deleted 7 days after the last message unless you press 📌 Keep. Deleting is final." = not kept, will be deleted. **Amber** "📌 KEPT FOREVER: this uncensored chat will NOT be deleted automatically. Press 🗑️ Release to let it be deleted 7 days after the last message." = kept. New answers get the box of the current state; both buttons rewrite all older answers at once |
| Let it be deleted again | **🗑️ Release**. It does **not** delete now: the box turns red and a blue line says "🗑️ Released on <date, time> — this chat will be deleted 7 days after the last message (on <day>)". Pressing it counts as activity, so the 7 days start then. **⋯** → **Unpin** also releases, but the boxes only change with the next answer |
| Hide it in the archive | does **not** keep it: archived chats are deleted after 7 days like the others |
| Delete it now | **⋯** → **Delete**: gone within 2 minutes |

- Check what it says even more than usual: it also invents things, just without warnings.
- Switching between Qwen4 and the uncensored model takes a few seconds extra.

### Web search

!!! info "Since 2026-12-14: the AI searches by itself"
    When a question needs current or exact facts (prices, versions, news, documentation), the AI searches the web on its own, **only through a VPN**: search engines never see it comes from our home, and without the VPN nothing goes out at all. Explaining, writing code or chatting sends nothing out.

| You see | Means |
|---|---|
| `🔎 searched (standard): "rtx 5090 price switzerland"` above the answer | it searched, with exactly these words. `standard`: Yahoo, Mwmbl, Mojeek and our own index; for everything, no safe-search filter |
| `🔎 searched (dmca): "…"` | it looked for something Western engines remove for copyright (films, music, books, software): Yandex plus our own index. Never used for politics, LGBT, Russia, Ukraine, war or human rights |
| `🔎 search failed …` | the VPN was down: it says so instead of guessing |
| sources under the answer | the pages it read; check them |

- It writes a **short query of its own** (at most 3 searches per answer) and leaves private details out: names, e-mail addresses, phone numbers, health details, keys. Mail addresses, phone numbers, IP addresses and keys are also cut out automatically before anything leaves.
- Want a search for sure: turn **Web Search** on in the message box; it then searches at least once.

## Files and images

| Works well | Notes |
|---|---|
| Screenshots, photos, scanned pages | it reads text in images and describes what it sees |
| PDF, Word, text, code files | long files fill the chat's memory (about 100 pages) |
| Several files at once | ask about one thing at a time for better answers |

Files you attach to a chat are deleted together with the chat (within 2 minutes). In a temporary chat they are never stored.

## Thinking

Before answering, the model thinks. The thinking sits in a folded **Thought** block above the answer: open it to see how it got there. Short questions still think for a few seconds; that's normal.

## Is the AI busy?

At the top of every chat a small pill shows if the AI is free. Click it for details.

| Pill | Means |
|---|---|
| 🟢 free | your message starts at once |
| ⏳ you're #2, ~1 min | your message waits: one request goes before yours, about a minute (rough) |
| 🟡 busy: 1 running, 1 waiting | others are using it: your message waits its turn |
| 🔴 benchmark running | a speed test runs: answers can take minutes |
| 🔄 switching model | the AI loads another model (some seconds) |
| ⚪ status unavailable | only the status is missing: the chat works as usual |

The details show a **rough** wait, which model is loaded, and how busy the machine is (graphics card, processor, memory). The memory bar has three parts: **programs**, **model data** (the AI models kept in RAM so they answer and switch fast; freed automatically if needed) and **free**. The processor bar counts the physical cores (`CPU 20 cores`, 100 % = all of them busy; the AI uses one thread per core). A low graphics card load while its memory is full is normal: the card waits for model parts that live in RAM. On a phone the pill is small (e.g. `🟢 free`, inside the top bar next to the chat title) and the details open as a sheet from the bottom: close it with the × or by tapping outside. Counts only, never who asks or what; **Your requests** in the details (your place in line) is shown only to you.

### Why you wait

The AI answers up to 3 requests at once and holds one model at a time. When more come in, a queue decides who goes next:

| Rule | What it means for you |
|---|---|
| Turns rotate | while others wait, nobody gets more than 2 of the 3 places; people take turns |
| Chats first | your chat goes before background work (speed tests, overnight jobs, the 🎯 precise planner) |
| Model switch | if you pick the other model (e.g. Uncensored) while the main one is busy, you wait at most about 5 minutes plus the answers already running; then the AI switches |
| Nothing is cut | a running answer always finishes; stopping your own answer frees your place at once |

## Speed line

Under each answer a small line shows how fast it was:

`⏱ 82.4 s total (waited 3.1 s) · ⚡ 32.0 tok/s · 2,183 tokens in 68.2 s · prompt 10,154 tokens at 717 tok/s (14.2 s) · draft 49 % accepted · cache 3,157`

| Part | Means |
|---|---|
| `82.4 s total` | how long you waited for the whole answer |
| `waited 3.1 s` | time in the queue or while the AI switched models (only shown when over 1 s) |
| `32.0 tok/s` | writing speed (a token is about ¾ of a word) |
| `2,183 tokens in 68.2 s` | length of the answer and how long writing took |
| `prompt … tokens at … tok/s` | how much it read first (your chat, files, instructions) and how fast |
| `draft … % accepted` | a helper guesses ahead; more accepted = faster |
| `cache` | tokens reused from your last message instead of read again |

The line is for you only: the AI never sees it. More detail: the **ⓘ** button under the answer.

## Tips

- Say who it is for and how long: "explain for a beginner, 5 lines".
- Paste the error message and the code, not just "it doesn't work".
- Ask for a table or a numbered list when you compare things.
- Wrong or odd answer: start a new chat and ask again, worded differently.
- Check facts, numbers and quotes it gives you: it can invent them.

## Not available

| Feature | Why |
|---|---|
| Share links | off: your chats can't be shared by link |
| Notes, channels, rating answers (👍/👎), status | off: privacy, nobody else can see any of it |
| Memory, calendar, automations, code runner | off: they slow every answer down, and nothing about you is stored |
| Chat tags and suggested follow-up questions | off: they used extra waiting time. The chat title is still made automatically |
