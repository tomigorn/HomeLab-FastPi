---
groups: [ai-users]
---
# AI chat: privacy

The AI runs at home. **No AI company** (OpenAI, Google, Alibaba, …) ever sees what you type.

## Who sees what

| Who | Sees your chats? |
|---|---|
| AI companies | **no**: the model runs on our own machine |
| Other users | **no**: everyone sees only their own chats. They can see your **name and e-mail** in the app's user list |
| The admin, in the chat app | **no**: opening, searching or exporting other people's chats and files is switched off |
| The admin, statistics | **only counts**: how many messages and tokens each person used per model and day. No text, no titles |
| The server itself | normal chats are **stored on the AI machine** until you delete them, **encrypted**: the disk unlocks only inside our home network. Deleting is final: the chat, its files and everything about it are gone from the server within 2 minutes, also from the free space of the disk. Temporary chats are not stored |
| Logs | which pages were opened (also that a chat tab was open: the busy pill polls), when and from which IP address, **never** what you wrote: web server log **about a week**; within 10 minutes the ids of your chats, files and folders and any search text in an address are removed from it. The AI machine's own logs a few days (size-capped) |
| Search engines | **only** when the AI decides a question needs the web (current prices, versions, news, docs): a **short query the AI writes**, never your whole message, shown above the answer (`🔎 searched …`). Names, health details and other private content are kept out of it by its instructions; mail addresses, phone numbers, IP addresses, keys and measured values (blood pressure, lab values, dates, ages) are cut out automatically (measured values are removed from search queries). For films, music, books and software that Western engines remove, it also asks Yandex (Russia), never for political topics. Always through a VPN, so they don't see it comes from us; if the VPN is down or not our VPN provider, search is switched off automatically |
| Law collections (LexFind, Fedlex, cantons, city of Zurich) | **only** for legal questions: a few general search words and the place ("Hunde Leinenpflicht", Bern), through the VPN, private details removed first. They see the words, not who asks |
| Our own search index | web search also asks our private index on the AI machine (YaCy): shared with nobody, it only reads a short list of public sites (Swiss law and tax, tech docs) through the VPN, your searches are not stored |
| Cloudflare | **no**: the AI chat and the Holy Grail login connect straight to our home, encrypted end to end to our server. Cloudflare only tells your device our home address (like a phone book) and sees nothing you type |
| Login logs | that you logged in, when, from which IP address and with which browser, **not** what you wrote: kept **90 days**. A login from a new country or an impossible journey alerts the admin (who, which country) |
| Attack protection | the web server log is also read by CrowdSec. When an attack pattern fires, only the attacker's IP address, the rule and the time are shared with CrowdSec's community, never what you wrote |
| Name lookups (DNS) | at home and on the VPN, our DNS server logs which addresses a device looked up (e.g. `ai.holy-grail.ch`): kept **7 days**. It asks the internet's address book (Quad9, Switzerland) **encrypted** |
| Voice | **off**: no microphone or read-aloud button. Browsers send speech to Google or Apple, so it stays off |
| Busy pill | **everyone** sees the same: whether the AI is busy, how many requests run or wait, the model, machine load. **Never** who asks or what |
| Power meter | the AI machine's smart plug reports its power use to the plug maker's cloud (Tuya): it shows **when** the AI is busy, never who or what |

## Uncensored model: 7 days

Chats with the uncensored model are **deleted permanently 7 days after their last message**: the chat, its files and everything about it. No recovery.

- **📌 Keep** (button under the answer) keeps the chat. **🗑️ Release** lets it be deleted again: at the next nightly run once its last message is older than 7 days. Only the button that fits is shown; a dated line under the answer says what you did and the deletion day.
- **Archive** does not keep a chat: archived chats are deleted like the others.

## Limits

- The encryption protects a stolen or thrown-away disk. While the AI machine runs, whoever has full control of it (the owner) could still read the stored data.
- File names of deleted uploads can stay in the file system's journal on the encrypted disk until it is overwritten in turn; the content is gone.
- One encrypted backup copy, replaced nightly; a deleted chat is gone from it within a day.
- A link you paste into a chat (any model) is checked once from our home address, then loaded through the VPN. Without a working VPN, the page is not loaded.

## For private things

1. Use a **Temporary Chat** (dotted chat bubble at the top of a new chat): nothing is saved, files neither.
2. Delete chats you no longer need: in the left list, **⋯** next to the chat → **Delete**. Within 2 minutes the chat and its files are gone from the server; there is no trash and no undo.

## Your browser

Your browser keeps its own history (chat titles in visited pages). For very private topics use a private window.
