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

!!! info "Live since 2026-12-14"
    Results come from Yahoo and Mwmbl plus our own small index; Google, Startpage and DuckDuckGo block our VPN for now. No safe-search filter.

Every model can search the web (the default one too). Turn **Web Search** on for the chat in the message box; your message then goes to search engines **through a VPN**: they never see it comes from our home, and without the VPN nothing goes out at all.

- **Your message is the search query**, word for word: keep it short and leave private details out ("Bern weather tomorrow", not your life story).
- It reads the top 3 pages and answers from them; check the links it names.

## Files and images

| Works well | Notes |
|---|---|
| Screenshots, photos, scanned pages | it reads text in images and describes what it sees |
| PDF, Word, text, code files | long files fill the chat's memory (about 100 pages) |
| Several files at once | ask about one thing at a time for better answers |

Files you attach to a chat are deleted together with the chat (within 2 minutes). In a temporary chat they are never stored.

## Thinking

Before answering, the model thinks. The thinking sits in a folded **Thought** block above the answer: open it to see how it got there. Short questions still think for a few seconds; that's normal.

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
| Web search | off by default per chat, for every model: only when you turn **Web Search** on, your message goes out, only through a VPN ([Web search](#web-search)) |
| Share links | off: your chats can't be shared by link |
| Notes, channels, rating answers (👍/👎), status | off: privacy, nobody else can see any of it |
| Memory, calendar, automations, code runner | off: they slow every answer down, and nothing about you is stored |
| Chat tags and suggested follow-up questions | off: they used extra waiting time. The chat title is still made automatically |
