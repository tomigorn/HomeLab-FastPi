# Batch live page

One page on the notes site that shows what a running batch is doing right now, so the owner never has to ask.

## What it does
- Page `~/notes/docs/claude/now.md` → `https://notes.holy-grail.ch/claude/now/`, linked first in the Claude index.
- Per item one section: title, model, state (📋 queued · 🔨 working · 🔍 verifying · ✅ done · ❌ blocked), start time.
- Below it the rough work per agent, taken from the brief Claude already wrote (3–7 lines, e.g. "backup DBs and volumes", "remove route + canary", "docs + commits"), each with who does it (`builder`, `verifier`) and ✅ when that agent has reported it.
- Claude updates it only at events it already handles (dispatch, agent report, verifier report, end): one small edit each, instead of the separate log line in the handoff note. No polling, no extra agent, no tokens while waiting.
- The browser reloads the page every 30 s by itself (a meta refresh in the page, static, no tokens; the site already rebuilds on save).
- No batch running: "No batch running", plus the link to the last report.

## Done-list
- [ ] `now.md` exists, renders on the site, reloads every 30 s, linked in `claude/index.md`, format check passes.
- [ ] During a batch: every item and its agent work lines are there from dispatch on; states change at each event.
- [ ] At the end: page shows "No batch running" + report link.
- [ ] `batch-homelab.md` gets one line: keep `now.md` current at each event (owner commits claude-config).
- [ ] Checked by a verifier screenshot of the page in the running and the idle state.

## Untouched
Backlog, reports, handoff notes (the log stays for resuming), the site build.

## Decisions
- 2026-11-22: high level per agent, from the brief, not live steps from inside the agents; as few tokens as possible.
