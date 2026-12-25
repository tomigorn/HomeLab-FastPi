---
groups: [ai-users]
---
# Using the chat

## The basics

| Want | Do |
|---|---|
| New topic | **New Chat** at the top left. One topic per chat: answers get better and faster |
| Think longer | the sliders button next to the send button → **Thinking** → **Think longer**: for hard questions, slower |
| Make or change a picture | just ask, see [Pictures](#pictures) |
| Chat that is **not saved** | **Temporary Chat** button (dotted chat bubble) at the top of a new chat, or type `/temporary` |
| Always temporary | profile picture → **Settings** → **Preferences** → **Temporary Chat by Default** |
| Attach a file or image | **+** in the message box, or drag it in, or paste a screenshot |
| More actions for an answer (edit, details, fork, continue) | **…** under the answer |
| Stop a long answer | the stop button where the send button was |
| Find an old chat | the list on the left, or search at the top of it |
| Delete a chat | in the left list, **⋯** next to the chat → **Delete**. **Final**: gone from the server within 2 minutes, with its files. No trash, no undo |
| Keep a chat at the top | **⋯** → **Pin**. **⋯** → **Unpin** to undo |
| Archive a chat | **⋯** → **Archive**: only hides it from the list (profile picture → **Settings** → **Archived Chats**). It is not deleted, and not protected either |

## One assistant for everything

You don't pick a model any more. **Assistant** answers questions, writes, searches the web, reads files and makes pictures. The only other entry is **⚠️ UNCENSORED** ([see below](#uncensored-model)).

Older chats with Qwen4 Deep or Qwen4 Code keep working; new chats use the assistant.

## Pictures

| Want | Write |
|---|---|
| A new picture | "Draw a fox in the snow", "a poster for our summer party, text: …" |
| Change it | "make the sky darker", "as an oil painting": as often as you like |
| Change your own photo | attach it with **+**, then "remove the car", "make the sweater blue" |
| Put something from one photo into another | attach both (up to three): "put the dog on the sofa" |
| Swap a person | attach both photos: "replace the man with the glasses with her": say who goes by glasses, hair or clothes |
| Add a person | attach both photos and say where: "hugging grandma from the side", "squatting in front", "next to them on the bench" |
| Taller, shorter | in a message of its own: "make her less tall", "as tall as the man next to her" |
| Other clothes | "give the woman with the red hair a white shirt" |
| Several things at once | say it all in one message: "give her a green coat and add a cartoon bear hugging her". Up to three steps, painted one after the other, so it takes longer; you see only the finished picture |
| Add a character or an animal | "a cartoon bear hugging her", "a dog in front of the group": the picture gets wider when there is no room (about 1½ minutes more). Look at the floor and the edges yourself: the AI does not notice everything there. Want it flat like a comic? Say "flat, hand-drawn" |
| Go on | "bigger", "more of them", "without the hat": always about the newest picture |
| Go back | "take the original", "the version before was better", "the one 2 pictures ago", "the one with the red hat" |
| Something real | name it exactly ("MacBook Neo in citrus", "Kunsthaus Graz"): it looks for real photos on the web first and shows the source |

- While it paints, a card shows the step and **when it is ready** ("ready around 21:17"), the wait for other chats included. About 1 minute for a new picture, 2 to 4 for a changed photo, up to 6 when it has to paint twice, about 2 more for every further wish; everybody else's chats wait while a picture is made.
- Below the picture you see the original and all versions. **Tap one to go on from there**: the first words appear in the message box, you write what should change. A tap on the big picture enlarges it, **Save** puts it on your device.
- One picture per answer. Say what to change for the next one.
- It checks every changed photo and paints it once more when something went wrong; if that fails too, it says so: ask again, with other words. Look closely at hands.
- Your photos stay on our machine. Only the name of a real thing goes out as a web search, through the VPN.
- Pictures are deleted together with the chat.

### What it looks up first

| Topic | What you get |
|---|---|
| Politics and history | open answers about every country, also where governments censor them, with independent sources. Children get an honest answer in simple words |
| Technical data, dates, versions, prices | the exact figure with its source |
| Swiss law | read live from the official collections: federal law, every canton, the city of Zurich. The exact text stands below the answer with a link. Name your canton or city in the question: without one it looks at federal law first |

!!! warning "Law: check before you act"
    The quoted text is official, the explanation is not legal advice, and an important article can also be missing, even the one the answer rests on. The line "⚠️ Genannt, aber nicht nachgelesen" ("named, but not looked up") lists articles the AI mentioned without reading them: look those up yourself. Towns: the city of Zurich and the municipalities of Glarus and Zug are read directly, for all others there is only a web search.

### 💻 hint: bigger coding tasks

When you ask for something big (an app, a website with login, a whole project, changes across several files, a lot of pasted code), the answer ends with a green box:

> 💻 **This is a bigger coding task.** It goes better in AI Code: VS Code / OpenCode on your computer; 🎯 precise mode for hard tasks.

| Means | Do |
|---|---|
| the chat still answered, but a chat is not the best place for a whole project | set up VS Code / OpenCode: [AI coding](coding.md); for hard tasks its 🎯 precise mode |
| small code questions (one function, a regex, an error message) get no box | nothing: the chat answers them directly, with a small test |

The box comes from fixed rules on your message, not from the AI's guess. Nothing switches by itself.

### Tools

The AI uses these by itself when your question needs them; each use shows above the answer.

| Tool | You see | Example |
|---|---|---|
| Web search | `🔎 searched (standard): "…"` | "What does an RTX 5090 cost right now?" |
| Read a link | `📄 read: example.org` | "Summarize https://example.org/news/…" |
| Date and time | the tool call above the answer | "What weekday is 24 March?", "How many days until Christmas?" |
| Calculator | the tool call above the answer | "What is 48731 × 9127 + 1234?" |

- Search and links go out **only through the VPN**; without it they fail and the AI says so. Date and calculator never leave the server.
- Before anything leaves, private details are cut out of what the AI sends: e-mail addresses, phone numbers, IBANs, keys and passwords, street addresses, measured health values (blood pressure, lab values, weight), birth dates and ages. You then see `🔒 1 private detail removed before web_search left`. A link that itself contains such details is not opened.

### Built-in skills

Four short instructions help with common tasks, without you doing anything: **web research** (two sources, links next to the facts), **explain and learn** (step by step, check questions at the end), **writing and email** (German or English, one finished version ready to copy, [placeholders] instead of invented names) and **code helper** (working code plus a small test).

## Uncensored model

**Qwen4 35B uncensored** is the uncensored version of the same model. Same speed and knowledge as the default.

!!! warning "Deleted after 7 days, unless kept"
    Always visible in every uncensored chat: the model name in the header starts with **⚠️ UNCENSORED** and shows the 7 days, a red warning icon, and a small **red line** under the newest answer (not kept) or an **amber line** (kept, see below). None of it can be switched off.

    Every chat that used the uncensored model (even one answer) is **deleted permanently 7 days after its last message**, with its files. No recovery, not even by the admin.

| Want | Do |
|---|---|
| Keep an uncensored chat | **📌 Keep** (small button under an answer; hover shows the name). The chat is never deleted automatically: the line under the newest answer turns **amber** at once and a blue line under that answer says "📌 Kept on <date, time> — this chat will NOT be deleted automatically." The chat shows under **Pinned** in the left list (reload the page if it does not show at once). Only the button that fits is shown: a kept chat shows 🗑️ Release, a chat that is not kept shows 📌 Keep |
| Which line means what | **Red** "UNCENSORED: deleted in 7 days unless 📌 Keep" = not kept: deleted for good 7 days after the last message. **Amber** "KEPT FOREVER: not deleted · 🗑️ Release undoes it" = kept |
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
| `🔎 searched (standard): "rtx 5090 price switzerland"` above the answer | it searched, with exactly these words. `standard`: Yahoo, Mwmbl and our own index; for everything, no safe-search filter |
| `🔎 searched (dmca): "…"` | it looked for something Western engines remove for copyright (films, music, books, software): Yandex plus our own index. Never used for politics, LGBT, Russia, Ukraine, war or human rights |
| `🔎 search failed …` | the VPN was down: it says so instead of guessing |
| sources under the answer | the pages it read; check them |

- It writes a **short query of its own** (at most 3 searches per answer) and leaves private details out: names, e-mail addresses, phone numbers, health details, keys. Mail addresses, phone numbers, IBANs, street addresses, IP addresses, keys and measured health values are also cut out automatically before anything leaves (see [Tools](#tools)).
- It decides by itself when to search. Want one for sure: write "look it up".

## Files and images

| Works well | Notes |
|---|---|
| Screenshots, photos, scanned pages | it reads text in images and describes what it sees |
| PDF, Word, text, code files | long files fill the chat's memory (about 100 pages) |
| Several files at once | ask about one thing at a time for better answers |

Files you attach to a chat are deleted together with the chat (within 2 minutes). In a temporary chat they are never stored.

## Thinking

Before answering, the model thinks. The thinking sits in a folded **Thought** block above the answer: open it to see how it got there. Normally it thinks briefly, so simple questions take a few seconds; with **Think longer** (sliders button next to the send button) up to 8 times longer.

## Is the AI busy?

A small pill appears at the top of the chat only when you would have to wait. No pill: your message starts at once. Click it for details.

| Pill | Means |
|---|---|
| ⏳ you're #2, ~1 min | your message waits: one request goes before yours, about a minute (rough) |
| 🟡 busy: 1 running, 1 waiting | others are using it: your message waits its turn |
| 🔴 benchmark running | a speed test runs: answers can take minutes |
| 🔄 switching model | the AI loads another model (some seconds) |

The details show a **rough** wait, which model is loaded, and how busy the machine is (graphics card, processor, memory). The memory bar has three parts: **programs**, **model data** (the AI models kept in RAM so they answer and switch fast; freed automatically if needed) and **free**. The processor bar counts the physical cores (`CPU 20 cores`, 100 % = all of them busy; the AI uses one thread per core). A low graphics card load while its memory is full is normal: the card waits for model parts that live in RAM. On a phone the pill is small (inside the top bar next to the chat title) and the details open as a sheet from the bottom: close it with the × or by tapping outside. Counts only, never who asks or what; **Your requests** in the details (your place in line) is shown only to you.

### Why you wait

The AI answers up to 3 requests at once and holds one model at a time. When more come in, a queue decides who goes next:

| Rule | What it means for you |
|---|---|
| Turns rotate | while others wait, nobody gets more than 2 of the 3 places; people take turns |
| Chats first | your chat goes before background work (speed tests, overnight jobs, the 🎯 precise planner) |
| Model switch | if you pick the other model (e.g. Uncensored) while the main one is busy, you wait at most about 5 minutes plus the answers already running; then the AI switches |
| Nothing is cut | a running answer always finishes; stopping your own answer frees your place at once |

## Speed line

Tap **ⓘ** under an answer to see how long it took, with a picture also which picture model and its time:

`⏱ 112 s · 🎨 Qwen-Image-Edit 95 s · ⚡ 32 tok/s`

`tok/s` is the writing speed (a token is about ¾ of a word). The line is for you only: the AI never sees it.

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
