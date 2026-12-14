---
groups: [ai-users]
---
# Coding tools

The AI also works inside your code editor or terminal: VS Code (Cline, Continue), OpenCode and Aider. They talk to the AI directly, not through the chat page.

## What you need

| | |
|---|---|
| Network | **our home network or the VPN into it**. Coding tools don't work over `ai.holy-grail.ch` (the login page is in the way) |
| Address (Base URL) | `http://192.168.1.196:8080/v1` (OpenAI-compatible) |
| API key | **ask the admin**. Keep it to yourself: never in a Git repo, a screenshot or a chat |
| AI awake | open `https://ai.holy-grail.ch` once first; the tools can't wake it |

## Model names

| Model id | Use for |
|---|---|
| `qwen4-35b-a3b` | planning, questions, tricky bugs: **thinks first** |
| `qwen4-35b-a3b-nothink` | applying changes, quick edits: same model, answers at once. Only skips thinking if the tool sends `chat_template_kwargs: {enable_thinking: false}` (snippets below do) |

Same model, two names: switching between them costs nothing. Context: **64k tokens** per request; set that in tools that ask.

Put the key in an environment variable, e.g. in `~/.bashrc`:

```bash
export LLAMA_API_KEY='<key from the admin>'
```

## VS Code: Cline

1. Install **Cline** from the Extensions view.
2. Cline settings → **API Provider**: **OpenAI Compatible**.
3. **Base URL**: `http://192.168.1.196:8080/v1`, **API Key**: your key, **Model**: `qwen4-35b-a3b`.
4. **Model Configuration** → **Context Window size**: `65536`; image support on.
5. Optional: tick **Use different models for Plan and Act**: Plan `qwen4-35b-a3b`, Act `qwen4-35b-a3b` (Cline can't turn thinking off; the `-nothink` name alone still thinks).
6. In Cline's settings turn off telemetry ("Allow error and usage reporting").

Cline counts tokens per task in the task header and in the history; it shows no speed (tok/s).

## VS Code: Continue

1. Install **Continue** from the Extensions view.
2. Open its `config.yaml` (Continue → settings → open config) and add:

```yaml
name: Holy Grail AI
version: 1.0.0
schema: v1
models:
  - name: Qwen4 (thinks)
    provider: openai
    apiBase: http://192.168.1.196:8080/v1
    apiKey: <key from the admin>
    model: qwen4-35b-a3b
    roles: [chat]
    capabilities: [tool_use, image_input]
  - name: Qwen4 (fast)
    provider: openai
    apiBase: http://192.168.1.196:8080/v1
    apiKey: <key from the admin>
    model: qwen4-35b-a3b-nothink
    roles: [edit, apply]
    requestOptions:
      extraBodyProperties:
        chat_template_kwargs: {enable_thinking: false}
```

This file holds your key: keep it on your machine, never in a repo. Chat plans, Edit/Apply uses the fast one.

Continue shows no token counts or speed per answer. Speed: about 40 tok/s writing, ~800 tok/s reading, like in the web chat's speed line.

## OpenCode

`opencode.json` in your project (or `~/.config/opencode/opencode.json` for all projects):

```json
{
  "$schema": "https://opencode.ai/config.json",
  "model": "holygrail/qwen4-35b-a3b",
  "update": "disable",
  "providers": {
    "holygrail": {
      "name": "Holy Grail AI",
      "package": "@opencode/ai/providers/openai-compatible",
      "settings": {
        "baseURL": "http://192.168.1.196:8080/v1",
        "apiKey": "{env:LLAMA_API_KEY}"
      },
      "models": {
        "qwen4-35b-a3b": { "name": "Qwen4 (thinks)" },
        "qwen4-35b-a3b-nothink": {
          "name": "Qwen4 (fast)",
          "body": { "chat_template_kwargs": { "enable_thinking": false } }
        }
      }
    }
  },
  "agents": {
    "plan": { "model": "holygrail/qwen4-35b-a3b" },
    "build": { "model": "holygrail/qwen4-35b-a3b-nothink" }
  }
}
```

**Tab** switches between plan (thinks, changes nothing) and build (writes code). Don't use `/share`: it uploads the session to OpenCode's servers.

## Aider (terminal)

```bash
export OPENAI_API_BASE=http://192.168.1.196:8080/v1
export OPENAI_API_KEY="$LLAMA_API_KEY"
aider --model openai/qwen4-35b-a3b
```

**Architect mode**: one model plans, a second applies the plan. Add `.aider.model.settings.yml` to your project:

```yaml
- name: openai/qwen4-35b-a3b-nothink
  edit_format: editor-diff
  extra_params:
    extra_body:
      chat_template_kwargs: {enable_thinking: false}
```

```bash
aider --architect --model openai/qwen4-35b-a3b --editor-model openai/qwen4-35b-a3b-nothink
```

## Which mode when

| Task | Use |
|---|---|
| Small fix, one file | build/act or Aider without architect, fast model |
| New feature, several files | plan first (thinking model), then build/act |
| "Why does this fail?" | chat with the thinking model, paste the error |
| Big repo | add only the files that matter: 64k tokens fill fast |

One graphics card: while someone else gets an answer, yours waits. Long agent tasks keep the AI busy for others too.
