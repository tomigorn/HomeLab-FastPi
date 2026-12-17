# AI images (owner only)

Make or change pictures in the AI chat. Everything runs on the AI machine at home; nothing leaves the house. For now only you see it.

## Make a picture

1. Open `https://ai.holy-grail.ch` and start a **New Chat**.
2. Pick the model **🎨 Image** (or **🎨 Image ⚠️ UNCENSORED** for adult, violent or satirical pictures).
3. Describe the picture. The AI asks 1–3 questions only when they matter, then shows the prompt in a box.
4. Press **🎨 Generate** under the answer. The picture appears after about 25 seconds, about 3 minutes with Chroma1-HD (longer when others are chatting; the chat AI pauses meanwhile). A line under it names the model that made it.
5. Not quite right? Press **🔁 Improve**: the AI looks at the picture, writes a short review with a score and, below 9/10, a better prompt and one new picture.
6. Want something else? Press **✏️ Change**, say what to change, then **🎨 Generate** again.

## Change a photo

1. In a **🎨 Image** chat, attach the photo with **+**.
2. Say what to change ("remove the man on the left", "make the sky a sunset").
3. Press **🎨 Generate**. Takes about 1 minute.

## Always blocked

| Blocked | Why |
|---|---|
| Anything sexual with minors | Illegal. Cannot be switched off |
| Sexual or compromising pictures of real people (named people, or any uploaded photo) | Their rights. Use an invented adult without a name |

A blocked request shows a red box. Only a count is kept, never the text.

## Delete

Pictures belong to their chat: delete the chat and the pictures are gone within 2 minutes. UNCENSORED image chats are deleted 7 days after the last message unless you press **📌 Keep**.

## Which model makes the picture

The AI picks the model for each picture and writes it into the prompt box. New pictures: **FLUX.2 klein 4B** (fast), **Chroma1-HD** when FLUX cannot (adult, gore, many art styles; no safety tuning, about 6 times slower). Photo changes: **Qwen-Image-Edit-2511**, **FLUX.2 klein 4B** for restyling the whole picture. The commands below set the defaults (used when the box names no model).

Automatic review rounds after every 🎨 Generate: Open WebUI → Admin → Functions → 🎨 Generate → ⚙️ Valves → `review_rounds` (0 = off, at most 3; each round is one more picture).

On the AI machine (`ssh ai-server-direct`):

| Want | Command |
|---|---|
| See the models | `sudo ai-image-model list` |
| Make pictures with another model | `sudo ai-image-model set generate chroma1-hd` |
| Change photos with another model | `sudo ai-image-model set edit flux2-klein-4b` |
| Back to the picks | `sudo ai-image-model set generate flux2-klein-4b` and `sudo ai-image-model set edit qwen-image-edit-2511` |
| Load edited prompting guides or model choices | `sudo ai-image-model refresh` |

Each switch makes one test picture; if it fails, the old model stays. Prompting guides per model: `Docker/ComfyUI/prompting/`. Details: README `Docker/ComfyUI` in the AI server repo.

## Open it to everyone with AI access

Later, when you want: in the AI server repo, `Docker/Open-WebUI/functions/image_setup.py`, change `IMAGE_FOR = "owner"` to `IMAGE_FOR = "ai-users"`, then run `bash Docker/Open-WebUI/functions/install.sh` on fastpi.
