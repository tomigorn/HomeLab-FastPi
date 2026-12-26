---
groups: [ai-users]
---
# Coding tools

The AI also works inside your code editor or terminal: VS Code (Cline, Continue), OpenCode and Aider. They talk to the AI directly, not through the chat page.

## What changed (16 Dec 2026)

Nothing changes for you unless you copy the new files below. In our first 45-minute test the new setup did not yet beat the old one (one run each, both hurt by long thinking); we keep measuring.

- **Check after every edit** (OpenCode): a small plugin runs your project's check and shows the AI its errors right away.
- **Formatter on** (OpenCode): code is formatted after each edit.
- **`scout` helper** (OpenCode, optional): searches the whole repo in its own memory and hands back only the facts.
- **Shorter `AGENTS.md`** (all tools): 10 rules plus your project's build/test/lint commands.
- **`finish` checklist** (all tools): format, lint, tests, done-list before "done".
- **🎯 precise mode** (new, opt-in): a second model writes the plan. See [Two modes by hand](#two-modes-by-hand).
- The default stays the same model (Qwen4), with thinking capped at 1,000 tokens while coding.

## One model that chooses: `coding-auto`

Set the model to `coding-auto` and just describe the task. The AI decides which way it takes and says so in its first line (🧭).

| Task | What happens | Time |
|---|---|---|
| Normal: question, small edit, clear error | Qwen4 does it | as usual |
| Hard: several parts, no known cause, a second attempt | Qwen4 reads the code, a second model (Flash-Next) writes one plan, Qwen4 builds along it | about 5 minutes more |
| Hard, but somebody else used the AI in the last 10 minutes | Qwen4 alone, it thinks longer | as usual |

- Overrule it: write `#hard` or `#normal` in your message.
- **Hard tasks are checked:** when the AI says it is done, it goes over the result once more with fresh eyes and fixes what it finds, 5 to 20 minutes more. For a normal task write `#check` in your message.
- **Long tasks:** the AI drops old results and thoughts from its memory to make room. Important rules belong in your task or in `AGENTS.md`, not somewhere in the middle.
- While the plan is written, nobody else gets an answer. That is why it only happens when nobody else is around. Your own chat on the web page counts as somebody else.

## Two modes by hand

| Mode | When | How |
|---|---|---|
| ⚡ everyday | always, the default | Qwen4 does everything |
| 🎯 precise | a bigger feature, **only when nobody else needs the AI** | Flash-Next writes the plan (`/plan-precise`), Qwen4 codes (`/build-next`) |

🎯 switches the model on the server: while Flash-Next plans, Qwen4 is off for **everyone** (chat and coding), and each switch waits up to 10 minutes for running answers. Check the status pill in the chat first: 🟢 free = OK.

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
| `coding-auto` | **the easy choice**: picks the way per task |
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
3. **Base URL**: `https://ai-api.holy-grail.ch/v1`, **API Key**: your key, **Model**: `coding-auto` (chooses by itself, see [above](#one-model-that-chooses-coding-auto)) or `qwen4-35b-a3b`.
4. **Model Configuration** → **Context Window size**: `65536`; image support on.
5. Leave **Use different models for Plan and Act** off.
6. In Cline's settings turn off telemetry ("Allow error and usage reporting").

Cline counts tokens per task in the task header and in the history; it shows no speed (tok/s).

- Put `AGENTS.md` ([below](#work-like-this)) into your project root; Cline reads it. Cline runs no check after edits by itself: the rules tell the AI to build after every file.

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

- `AGENTS.md` ([below](#work-like-this)) goes to `.continue/rules/agents.md` in your project. Continue runs no check after edits by itself: the rules tell the AI to build after every file.
- 🎯 precise mode: add a third model with `model: qwen3.8-flash-next`, `roles: [chat]` and pick it only for the plan step.

Continue shows no token counts or speed per answer. Speed: about 34 tok/s writing, ~700 tok/s reading, like in the web chat's speed line.

## OpenCode

Three parts, all in `~/.config/opencode/` (for all projects) or `.opencode/` in one project:

1. `opencode.json`: models, agents, commands, settings (below).
2. `plugins/check/index.ts`: runs your project's check after every edit and shows the AI its errors (below).
3. `skills/finish/SKILL.md`: the checklist before "done" (below).

```json
{
  "$schema": "https://opencode.ai/config.json",
  "model": "holygrail/qwen4-35b-a3b",
  "small_model": "holygrail/qwen4-35b-a3b#nothink",
  "default_agent": "build",
  "update": "disable",
  "share": "disabled",
  "formatter": true,
  "compaction": { "auto": true, "background": false, "keep": { "tokens": 8000 }, "buffer": "20%" },
  "tool_output": { "max_lines": 400, "max_bytes": 20000 },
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
        },
        "qwen3.8-flash-next": {
          "name": "Flash-Next (planner, switches the model)",
          "limit": { "context": 65536, "output": 16384 }
        }
      }
    }
  },
  "agents": {
    "build": {
      "description": "Everyday coding: small checked steps; follows docs/working/plan.md when it has open steps",
      "model": "holygrail/qwen4-35b-a3b#think1k",
      "system": "Follow AGENTS.md. Code only through the write and edit tools, never drafted in thinking. Fix the check errors shown after each edit before the next file. Read only the files the step needs; a search across the whole repo may go to the scout subagent, then wait for its answer. Before saying done: load the finish skill and do it."
    },
    "scout": {
      "description": "Read-only search in its own context; returns only the facts (path:line, exact names)",
      "mode": "subagent",
      "model": "holygrail/qwen4-35b-a3b#nothink",
      "system": "Find facts in the repository for another agent. Change nothing. Answer in at most 15 lines, each fact with path:line and exact names. Not found: say where you looked.",
      "permissions": [
        { "action": "*", "resource": "*", "effect": "deny" },
        { "action": "read", "resource": "*", "effect": "allow" },
        { "action": "grep", "resource": "*", "effect": "allow" },
        { "action": "glob", "resource": "*", "effect": "allow" }
      ]
    },
    "clarify": {
      "description": "Asks up to 5 questions, then writes docs/working/spec.md",
      "model": "holygrail/qwen4-35b-a3b#think8k",
      "system": "You are the clarify step. Follow AGENTS.md. Ask at most 5 questions (why it matters, options, one marked as recommended), then write docs/working/spec.md with Goal, Scope, Decisions, Done-list, Untouched. No code.",
      "permissions": [
        { "action": "edit", "resource": "*", "effect": "deny" },
        { "action": "edit", "resource": "docs/working/*", "effect": "allow" }
      ]
    },
    "plan": {
      "description": "Writes docs/working/plan.md: small steps, each with a verify command",
      "model": "holygrail/qwen4-35b-a3b#think8k",
      "system": "You are the plan step. Follow AGENTS.md. Write docs/working/plan.md, one line per step: '- [ ] N. what | files | verify: command -> result | covers: done-list items'. Last step: full check. No code.",
      "permissions": [
        { "action": "edit", "resource": "*", "effect": "deny" },
        { "action": "edit", "resource": "docs/working/*", "effect": "allow" }
      ]
    },
    "plan-precise": {
      "description": "Precise plan with Flash-Next: switches the model on the server, blocks everyone else meanwhile",
      "model": "holygrail/qwen3.8-flash-next",
      "system": "You are the plan step. Follow AGENTS.md. Write docs/working/plan.md, one line per step: '- [ ] N. what | files | verify: command -> result | covers: done-list items'. Last step: full check. No code.",
      "permissions": [
        { "action": "edit", "resource": "*", "effect": "deny" },
        { "action": "edit", "resource": "docs/working/*", "effect": "allow" }
      ]
    }
  },
  "commands": {
    "clarify": { "agent": "clarify", "description": "Questions, then spec", "template": "Clarify step for this task:\n\n$ARGUMENTS" },
    "plan": { "agent": "plan", "description": "Plan from the spec", "template": "Plan step: read docs/working/spec.md, write docs/working/plan.md." },
    "plan-precise": { "agent": "plan-precise", "description": "Plan with Flash-Next (blocks others)", "template": "Plan step: read docs/working/spec.md, write docs/working/plan.md." },
    "build-next": { "agent": "build", "description": "Next plan step", "template": "Build step: do the next unchecked step of docs/working/plan.md only, verify it, check it off, update docs/working/progress.md, then stop." }
  }
}
```

`think8k` / `think1k` cap the thinking per answer (8,000 / 1,000 tokens), `nothink` turns it off (also for `small_model`, which names chats). Don't use `/share`: it uploads the session to OpenCode's servers.

??? note "plugins/check/index.ts (check after every edit)"

    Runs after each edit of a code file. Command: the environment variable `OPENCODE_CHECK`, else the first line of `.opencode/check` in your project, else it guesses from the nearest `Cargo.toml`, `go.mod` or `tsconfig.json` above the file (`cargo check`, `go vet`, `tsc --noEmit`), or compiles a Python file. Only errors reach the AI (last 40 lines).

    ```ts
    // After each edit or write of a code file: run the project's check and append failures to the tool result the model sees.
    // Command: env OPENCODE_CHECK, else the first line of .opencode/check in the project, else detected from the nearest Cargo.toml, go.mod or tsconfig.json above the file, else py_compile for *.py.
    import { Plugin } from "@opencode/plugin"
    import { spawnSync } from "node:child_process"
    import { existsSync, readFileSync } from "node:fs"
    import { dirname, isAbsolute, join, relative, resolve } from "node:path"

    const CODE = /\.(rs|go|ts|tsx|js|jsx|mjs|py|c|h|cc|cpp|hpp|java|kt|cs|toml)$/
    const MAX_LINES = 40

    const MARKERS: [string, string][] = [
      ["Cargo.toml", "cargo check --all-targets --quiet --message-format short"],
      ["go.mod", "go vet ./..."],
      ["tsconfig.json", "npx --no-install tsc --noEmit --pretty false"],
    ]

    // returns [command, directory to run it in]
    function command(root: string, file: string): [string, string] | undefined {
      if (process.env.OPENCODE_CHECK) return [process.env.OPENCODE_CHECK, root]
      const own = join(root, ".opencode", "check")
      if (existsSync(own)) {
        const c = readFileSync(own, "utf8").split("\n")[0].trim()
        return c ? [c, root] : undefined
      }
      const abs = isAbsolute(file) ? file : resolve(root, file)
      for (let d = dirname(abs); !relative(root, d).startsWith(".."); d = dirname(d)) {
        for (const [marker, cmd] of MARKERS) if (existsSync(join(d, marker))) return [cmd, d]
        if (d === root || d === dirname(d)) break
      }
      if (file.endsWith(".py")) return [`python3 -m py_compile '${abs.replace(/'/g, "'\\''")}'`, root]
      return undefined
    }

    export default Plugin.define({
      id: "check-after-edit",
      async setup(ctx) {
        await ctx.tool.hook("execute.after", async (e) => {
          if (e.status !== "completed" || !["edit", "write", "patch"].includes(e.tool)) return
          const input = (e.input ?? {}) as Record<string, unknown>
          const file = String(input.path ?? input.filePath ?? input.file ?? "")
          if (e.tool !== "patch" && !CODE.test(file)) return
          const root = ctx.location?.directory ?? process.cwd()
          const found = command(root, file)
          if (!found) return
          const [cmd, dir] = found
          const r = spawnSync("sh", ["-c", cmd], { cwd: dir, encoding: "utf8", timeout: 180_000, maxBuffer: 8 << 20 })
          if (r.status === 0) return
          const out = `${r.stdout ?? ""}${r.stderr ?? ""}`.trim().split("\n")
          const tail = out.slice(-MAX_LINES).join("\n")
          const note = `\n\n[check failed: ${cmd} in ${relative(root, dir) || "."}]${out.length > MAX_LINES ? ` (last ${MAX_LINES} of ${out.length} lines)` : ""}\n${tail}\nFix this before the next file.`
          const c = e.result?.content
          const parts = typeof c === "string" ? [{ type: "text", text: c }] : [...(c ?? [])]
          e.result = { ...e.result, content: [...parts, { type: "text", text: note }] }
        })
      },
    })
    ```

??? note "skills/finish/SKILL.md (before done)"

    ```markdown
    ---
    name: finish
    description: Final gate before saying a task or step is done - Format, Lint, Test, done-list check, progress.md, commit
    ---
    Do these in order; fix and repeat until all pass.
    1. Format: the Format command from AGENTS.md (Rust: `cargo fmt`), then check it is clean (`cargo fmt --check`).
    2. Lint: the Lint command (Rust: `cargo clippy --all-targets -- -D warnings`). Fix the warnings, do not silence them.
    3. Test: the Test command; all pass.
    4. Done-list: go through `docs/working/spec.md` (or the task) item by item; each one met, checked by a command or by looking.
    5. Update `docs/working/progress.md` (Done, Next, Open) and commit: `git add -A && git commit -m "<what>"`. Never push.
    6. Report in a few lines: what is done, the check results, what is open.
    ```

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
| 2. Plan | `/plan` (🎯 `/plan-precise`) | Act / Agent mode: "Do the Plan step" | `docs/working/plan.md`: small steps, each with a check command |
| 3. Build | `/build-next`, again for every step | new task per step: "Do the next Build step" | code + tests, `docs/working/progress.md` |

- Start a **new session** for every build step: the notes in `docs/working/` carry over, the old chat doesn't need to.
- Check yourself after each step: run the tests, read the diff.
- Put the rules below into your project as `AGENTS.md` (OpenCode and Cline read it; Continue: `.continue/rules/agents.md`).

??? note "AGENTS.md (copy into your project, fill in Project)"

    ```markdown
    # AGENTS.md
    <!-- Template: fill in Project, delete what does not apply, keep it under 40 lines. -->

    ## Project
    - What: <one line>
    - Build: `cargo build` · Test: `cargo test` · Lint: `cargo clippy --all-targets -- -D warnings` · Format: `cargo fmt`
    - Layout: `src/` code, `tests/` tests, `docs/` docs
    - Never touch: <paths, e.g. secrets/, generated files>

    ## Always
    1. Code goes into files with the write or edit tool. Think in a few short lines; never draft code in your thinking.
    2. One file per write, at most ~150 lines; split bigger files into several edits.
    3. After each edit the check runs by itself and its errors are appended to the tool result: fix them before the next file. No check shown: run Build yourself after every file.
    4. A step is done only when Test, Lint and Format pass. Run Format before you say done.
    5. Read only the files the step needs. A search across the whole repo may go to the `scout` subagent (OpenCode); wait for its answer.
    6. Read each file once. Copy facts you need (names, exact strings, numbers) into Notes of `docs/working/progress.md`.
    7. After a context reset: read `docs/working/progress.md`, then check with `git status` and Test. Trust no summary.
    8. Do not ask what the repo answers. Stay inside the task: no extra features, no unrelated changes.
    9. Same error twice: stop that approach, note it in `progress.md`, try another one.
    10. Commit after each passing step: `git add -A && git commit -m "<step>"`. Never push.

    ## Bigger tasks: clarify → plan → build
    | Step | OpenCode | Writes |
    |---|---|---|
    | Clarify | `/clarify <task>` | `docs/working/questions.md`, then `spec.md` |
    | Plan | `/plan` (🎯 precise: `/plan-precise`) | `docs/working/plan.md` |
    | Build | `/build-next`, repeat in a new session | code, tests, `docs/working/progress.md` |

    `progress.md`: `## Done` · `## Next` · `## Notes` · `## Decisions` · `## Open`
    ```

## Which mode when

| Task | Use |
|---|---|
| Small fix, one file | build/act or Aider without architect, fast model |
| New feature, several files | plan first (thinking model), then build/act |
| "Why does this fail?" | chat with the thinking model, paste the error |
| Big repo | add only the files that matter: 64k tokens fill fast |

One graphics card: while someone else gets an answer, yours waits. Long agent tasks keep the AI busy for others too.
