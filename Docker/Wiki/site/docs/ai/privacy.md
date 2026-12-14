---
groups: [ai-users]
---
# AI chat: privacy

The AI runs at home. **No AI company** (OpenAI, Google, Alibaba, …) ever sees what you type.

## Who sees what

| Who | Sees your chats? |
|---|---|
| AI companies | **no**: the model runs on our own machine |
| Other users | **no**: everyone sees only their own chats |
| The admin, in the chat app | **no**: opening, searching or exporting other people's chats and files is switched off |
| The admin, statistics | **only counts**: how many messages and tokens each person used per model. No text, no titles |
| The server itself | normal chats are **stored on the AI machine** until you delete them, **encrypted**: the disk unlocks only inside our home network. Deleting is final: the chat, its files and everything about it are gone from the server within 2 minutes. Temporary chats are not stored |
| Logs | which pages were opened and when, **never** what you wrote |
| Search engines | **only** with the uncensored model and **Web Search** switched on: your message as the search query, through a VPN, so they don't see it comes from us. Paused for now |
| Cloudflare | **technically yes**: from outside our home network your text passes Cloudflare's network on the way in, like on every Holy Grail page. Cloudflare is a network company, not an AI company |
| Login logs | that you logged in and when, **not** what you wrote |

## Uncensored model: 7 days

Chats with the uncensored model are **deleted permanently 7 days after their last message**: the chat, its files and everything about it. No recovery.

- **Pin** a chat (**⋯** → **Pin**) to keep it. **Unpin** it and it is deleted at the next nightly run once its last message is older than 7 days.
- **Archive** does not keep a chat: archived chats are deleted like the others.

## Limits

- The encryption protects a stolen or thrown-away disk. While the AI machine runs, whoever has full control of it (the owner) could still read the stored data.
- Deleted data can stay on the disk physically for a while until it is overwritten.
- There are no backups of the chats.
- A link you paste into a chat (any model) is opened by the AI machine from our home address, like a normal browser visit.

## For private things

1. Use a **Temporary Chat** (dotted chat bubble at the top of a new chat): nothing is saved, files neither.
2. Delete chats you no longer need: in the left list, **⋯** next to the chat → **Delete**. Within 2 minutes the chat and its files are gone from the server; there is no trash and no undo.

## Your browser

Your browser keeps its own history (chat titles in visited pages). For very private topics use a private window.
