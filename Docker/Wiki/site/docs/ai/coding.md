---
groups: [ai-users]
---
# Coding tools

The AI also works inside your code editor or terminal: VS Code (Cline, Continue), OpenCode and Aider. They talk to the AI directly, not through the chat page.

## What you need

| | |
|---|---|
| Network | **our home network or the VPN into it**. Coding tools don't work over `ai.holy-grail.ch` (the login page is in the way) |
| Address (Base URL) | `https://ai-api.holy-grail.ch/v1` (OpenAI-compatible, encrypted). The name only exists in our home DNS: no answer = your device doesn't use it (VPN on? DNS 192.168.1.2?) |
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
3. **Base URL**: `https://ai-api.holy-grail.ch/v1`, **API Key**: your key, **Model**: `qwen4-35b-a3b`.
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
    apiBase: https://ai-api.holy-grail.ch/v1
    apiKey: <key from the admin>
    model: qwen4-35b-a3b
    roles: [chat]
    capabilities: [tool_use, image_input]
  - name: Qwen4 (fast)
    provider: openai
    apiBase: https://ai-api.holy-grail.ch/v1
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

`opencode.json` in your project (or `~/.config/opencode/opencode.json` for all projects). It sets up the three steps of [Work like this](#work-like-this): agents `clarify`, `plan`, `build` and the commands `/clarify`, `/plan`, `/build-next`.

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
        "baseURL": "https://ai-api.holy-grail.ch/v1",
        "apiKey": "{env:LLAMA_API_KEY}"
      },
      "models": {
        "qwen4-35b-a3b": {
          "name": "Qwen4",
          "limit": { "context": 65536, "output": 16384 },
          "variants": [
            { "id": "think8k", "body": { "reasoning_budget_tokens": 8192 } },
            { "id": "think1k", "body": { "reasoning_budget_tokens": 1024 } },
            { "id": "nothink", "body": { "chat_template_kwargs": { "enable_thinking": false } } }
          ]
        }
      }
    }
  },
  "agents": {
    "clarify": {
      "description": "Asks up to 5 questions, then writes docs/working/spec.md",
      "model": "holygrail/qwen4-35b-a3b#think8k",
      "system": "You are the clarify step. Follow the Always and Clarify sections of AGENTS.md. No code.",
      "permissions": [
        { "action": "edit", "resource": "*", "effect": "deny" },
        { "action": "edit", "resource": "docs/working/*", "effect": "allow" }
      ]
    },
    "plan": {
      "description": "Writes docs/working/plan.md: small steps, each with a verify command",
      "model": "holygrail/qwen4-35b-a3b#think8k",
      "system": "You are the plan step. Follow the Always and Plan sections of AGENTS.md. No code.",
      "permissions": [
        { "action": "edit", "resource": "*", "effect": "deny" },
        { "action": "edit", "resource": "docs/working/*", "effect": "allow" }
      ]
    },
    "build": {
      "description": "Does the next step of docs/working/plan.md and checks it",
      "model": "holygrail/qwen4-35b-a3b#think1k",
      "system": "You are the build step. Follow the Always and Build sections of AGENTS.md. Code only through the write and edit tools."
    }
  },
  "commands": {
    "clarify": { "agent": "clarify", "description": "Questions, then spec", "template": "Clarify step for this task:\n\n$ARGUMENTS" },
    "plan": { "agent": "plan", "description": "Plan from the spec", "template": "Plan step: read docs/working/spec.md, write docs/working/plan.md." },
    "build-next": { "agent": "build", "description": "Next plan step", "template": "Build step: do the next unchecked step of docs/working/plan.md only, verify it, check it off, update docs/working/progress.md, then stop." }
  },
  "share": "disabled"
}
```

`think8k` / `think1k` cap the thinking per answer (8,000 / 1,000 tokens), `nothink` turns it off. Pick an agent in the agent list. Don't use `/share`: it uploads the session to OpenCode's servers.

## Aider (terminal)

```bash
export OPENAI_API_BASE=https://ai-api.holy-grail.ch/v1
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

## Work like this

The local model gets lost in long tasks: it plans whole files in its head, then runs out of memory (64k) and starts over. Small steps with notes in files work better.

| Step | OpenCode | Cline / Continue | Result |
|---|---|---|---|
| 1. Clarify | `/clarify <task>` | Plan mode: "Do the Clarify step for: …" | up to 5 questions, then `docs/working/spec.md` with a done-list |
| 2. Plan | `/plan` | Act / Agent mode: "Do the Plan step" | `docs/working/plan.md`: small steps, each with a check command |
| 3. Build | `/build-next`, again for every step | new task per step: "Do the next Build step" | code + tests, `docs/working/progress.md` |

- Start a **new session** for every build step: the notes in `docs/working/` carry over, the old chat doesn't need to.
- Check yourself after each step: run the tests, read the diff.
- Put the rules below into your project as `AGENTS.md` (OpenCode and Cline read it; Continue: `.continue/rules/agents.md`).

??? note "AGENTS.md (copy into your project)"

    ```markdown
    # Working rules

    Work in three steps, each in its own session. Everything worth keeping goes into a file under `docs/working/`; the conversation is lost after a context reset.

    | Step | Command | Writes |
    |---|---|---|
    | Clarify | `/clarify <task>` | `docs/working/questions.md`, then `docs/working/spec.md` |
    | Plan | `/plan` | `docs/working/plan.md` |
    | Build | `/build-next` (repeat) | code, tests, `docs/working/progress.md` |

    ## Always
    1. Code goes into files with the write or edit tool. Never draft code in your thinking: think in a few short lines, then call the tool.
    2. One file per write, at most ~150 lines per write; split bigger files into several edits.
    3. After every code file run the check (Rust: `cargo check`, then `cargo test`). Let the compiler answer API questions. Read library sources only when an error stays unclear, once, narrowly.
    4. Read each file once. Copy the facts you need (names, exact strings, numbers) into the Notes of `docs/working/progress.md`; after a context reset read `progress.md` instead of the files.
    5. Never trust a summary (yours, a compaction's, `progress.md`) that says something exists or passes: check with `ls`, `git status` and the test command.
    6. Do not ask what the repo answers: read the README, docs and existing code first.
    7. Stay inside the task and the spec: no extra features, no unrelated changes.
    8. Same error twice: stop that approach, note it in `progress.md`, try a different one.

    ## Clarify
    1. Read the task, the README and the files the task names. Nothing else yet.
    2. Find what is unclear and cannot be decided from the repo or from best practice. Ask at most 5 questions, only those that change the result. Each question: why it matters, 2–3 options with their consequences, one marked ⭐ (recommended).
    3. Write them to `docs/working/questions.md` (`## Q1 …`) and stop. Asked in a chat: ask them there too, then wait.
    4. With the answers: write `docs/working/spec.md`: Goal, Scope (in / out), Decisions (each answer, one line), Done-list (numbered, each item checkable by a command or by looking), Untouched. No code.

    ## Plan
    1. Read `docs/working/spec.md` (and `progress.md` if it exists). Look at the code only where a step needs a file name.
    2. Write `docs/working/plan.md`: numbered steps in build order, one line each:
       `- [ ] 3. <what> | files: <paths> | verify: <exact command> → <expected result> | covers: done-list 2, 5`
    3. Small steps: one file or one function plus its test, about 30 min. First step makes the project build; tests before the code they test; risky parts early.
    4. Last step: full check (build, all tests, lint, format) against every done-list item.
    5. No code in this step.

    ## Build
    One step at a time; never start a step before the previous one passes its verify command.
    1. Read `docs/working/progress.md` and `docs/working/plan.md`. Check the real state: `git status`, `ls`, the last done step's verify command.
    2. Take the first `- [ ]` step. Too big? Split it in `plan.md` first.
    3. Test first where the step has one: write the test, run it, see it fail.
    4. Write the code with the edit tool; run the verify command; fix until it passes.
    5. Mark the step `- [x]` in `plan.md`. Update `progress.md` (Done, Next, Notes, Decisions, Open). Commit: `git add -A && git commit -m "<step>"`.
    6. Asked for one step (`/build-next`): stop here. Otherwise go on with the next step.

    `progress.md` layout: `## Done` (step, files, verify result) · `## Next` · `## Notes` (facts copied from files) · `## Decisions` · `## Open`.
    ```

## Which mode when

| Task | Use |
|---|---|
| Small fix, one file | build/act or Aider without architect, fast model |
| New feature, several files | plan first (thinking model), then build/act |
| "Why does this fail?" | chat with the thinking model, paste the error |
| Big repo | add only the files that matter: 64k tokens fill fast |

One graphics card: while someone else gets an answer, yours waits. Long agent tasks keep the AI busy for others too.
