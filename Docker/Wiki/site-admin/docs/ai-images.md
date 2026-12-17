# AI images (owner only)

Make or change pictures in the AI chat. Everything runs on the AI machine at home; nothing leaves the house. For now only you see it.

## Make a picture

1. Open `https://ai.holy-grail.ch` and start a **New Chat**.
2. Pick the model **🎨 Image** (or **🎨 Image ⚠️ UNCENSORED** for adult, violent or satirical pictures).
3. Describe the picture. The AI asks 1–3 questions only when they matter, then shows the prompt in a box.
4. Press **🎨 Generate** under the answer. The picture appears after about 25 seconds (longer when others are chatting; the chat AI pauses meanwhile).
5. Want it different? Press **✏️ Change**, say what to change, then **🎨 Generate** again.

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

## Switch the picture model

Two models are in use: **FLUX.2 klein 4B** makes pictures, **Qwen-Image-Edit-2511** changes photos. **Chroma1-HD** is installed too (more photo-like, no safety tuning, but about 6 times slower).

On the AI machine (`ssh ai-server-direct`):

| Want | Command |
|---|---|
| See the models | `sudo ai-image-model list` |
| Make pictures with another model | `sudo ai-image-model set generate chroma1-hd` |
| Change photos with another model | `sudo ai-image-model set edit flux2-klein-4b` |
| Back to the picks | `sudo ai-image-model set generate flux2-klein-4b` and `sudo ai-image-model set edit qwen-image-edit-2511` |

Each switch makes one test picture; if it fails, the old model stays. Details: README `Docker/ComfyUI` in the AI server repo.

## Open it to everyone with AI access

Later, when you want: in the AI server repo, `Docker/Open-WebUI/functions/image_setup.py`, change `IMAGE_FOR = "owner"` to `IMAGE_FOR = "ai-users"`, then run `bash Docker/Open-WebUI/functions/install.sh` on fastpi.
