# AI images

Everything runs on the AI machine at home. Everyone makes and changes pictures by asking the **Assistant**: see the guide, "Using the chat", Pictures.

## Uncensored images (owner only)

1. Open `https://ai.holy-grail.ch`, **New Chat**, pick **🎨 Image ⚠️ UNCENSORED**.
2. Describe the picture, or attach a photo with **+** and say what to change. The AI shows the prompt in a box.
3. Press **🎨 Generate** under the answer. A line under the picture names the model that made it.
4. **🔁 Improve**: a short review with a score and, below 9/10, one new picture. **✏️ Change**: say what to change, then **🎨 Generate** again.

## Delete

Pictures belong to their chat: delete the chat and the pictures are gone within 2 minutes. UNCENSORED image chats are deleted 7 days after the last message unless you press **📌 Keep**.

## Which model makes the picture

The AI picks the model for each picture and writes it into the prompt box. New pictures: **FLUX.2 klein 4B** (fast), **Chroma1-HD** for many art styles (uncensored, about 6 times slower). Photo changes: **Qwen-Image-Edit-2511**, **FLUX.2 klein 4B** for restyling the whole picture. The commands below set the defaults (used when the box names no model).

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
