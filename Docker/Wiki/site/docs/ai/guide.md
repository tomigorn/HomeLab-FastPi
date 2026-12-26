---
groups: [ai-users]
---
# How to use the AI

From the first question to VS Code. For the chat you only need `https://ai.holy-grail.ch` and your Holy Grail login ([first login, step by step](index.md#first-login)).

## 1. Ask something

1. **New Chat** at the top left. One topic per chat: the answers get better and faster.
2. Write the way you would ask a person, and press Enter.
3. Not quite right? Just answer: "shorter", "in German", "explain it to a child".

| Try this | What happens |
|---|---|
| "Write a friendly reminder for an unpaid invoice" | a text you can copy |
| "What does the RTX 5090 cost in Switzerland?" | it searches the web by itself and shows its sources |
| "How long is the notice period for my flat in Zurich?" | it reads the law and quotes it word for word |
| a PDF with **+**, then "sum this up in five points" | it reads the document |

Good questions say **for whom**, **how long** and **what for**. "A text about cats" becomes much better as "a funny text about cats for a child, ten sentences".

## 2. Make and change pictures

Ask in the same chat, nothing to switch on.

1. "Draw a fox in the snow", or attach your own photo with **+** and say what should change.
2. A card shows when the picture is ready, usually after 1 to 4 minutes.
3. Go on: "make the sky darker", "add a bear who hugs her".

![The picture, all versions below it, and the buttons](../assets/ai/guide-picture.png){ width="320" }

- **Tap an older version** to go on from there.
- **Save** puts the picture on your device.
- Look closely at hands, floor and edges: that is where mistakes happen.

More examples: [Pictures](chat.md#pictures).

## 3. Which entry do I pick?

The name next to the send button. You can stay with **Chat**.

| Entry | For | Good to know |
|---|---|---|
| **Chat** | everything: questions, texts, web, files, pictures, law | already chosen in every new chat |
| **Uncensored chat** | when Chat refuses something that is fine to ask | same knowledge, invents a bit more. **Deleted 7 days after the last message**, unless you press 📌 Keep |

For a hard question press the sliders button next to the send button → **Thinking** → **Think longer**.

## 4. Use it in VS Code

Here the AI works in your project: it reads files, changes them and runs commands, after asking you. It only works in our home network or through our VPN (a protected connection from outside into our home network), and it needs an API key, a kind of password for programs. **Ask Tom for both.**

1. Open `https://ai.holy-grail.ch` once and wait until the chat shows up: that wakes the AI. The tools cannot do it, and after 30 minutes without use it sleeps again.
2. In VS Code open **Extensions**, search **Cline**, press **Install**.
3. Click the Cline icon in the bar on the left, then the gear at the top of its panel, and fill in:

    | Field | Value |
    |---|---|
    | API Provider | OpenAI Compatible |
    | Base URL | `https://ai-api.holy-grail.ch/v1` |
    | API Key | your key |
    | Model | `coding-auto` |
    | Context Window (under Model Configuration) | `65536` |

4. Open a project folder and describe the task: "Add a dark mode switch to the settings page".
5. The first line (🧭) says how it works on it. Normal tasks start at once. For hard ones a second model writes a plan first, about 5 minutes more.

Good to know:

- Force it: write `#hard` or `#normal` in your message.
- Hard tasks are checked at the end, 5 to 20 minutes more. For any other task write `#check`.
- Use Git, and read what it changed before you keep it.
- Never put the key into a project, a screenshot or a chat.

Other tools (Continue, OpenCode, Aider) and all settings: [Coding tools](coding.md).

## 5. What to watch out for

- **It can be wrong and still sound sure.** Check numbers, medical, legal and money matters. Tap the sources.
- **Private stays private:** it runs on a machine at home, no AI company sees your chats. Only web searches go out, without your name and through a VPN. [Privacy](privacy.md)
- **Deleting is final:** **⋯** next to a chat → **Delete**. For something that should not be saved at all: **Temporary Chat**, the dotted bubble at the top.

## 6. It doesn't work

| What | Do |
|---|---|
| A waiting page | the machine was asleep. Leave the page open, it takes about 3 minutes |
| It asks for a code | normal, every 14 days: the 6 digits from your authenticator app |
| "Busy" at the top, or a wait | others are using it. It goes on by itself |
| VS Code says "connection refused" or finds no server | home network or VPN on? Opened the chat page once? |
| Anything else | [AI problems](help.md) |
