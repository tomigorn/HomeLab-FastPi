# Home-Assistant: live check for automations

A command that proves an automation really works in the running HA: fire it, see the target entity change, put the entity back. Used by the verifier after every HA automation change.

## What it does
- `live-check trigger <automation> <entity> <state>`: remembers the entity's state, fires the automation (conditions skipped), waits up to 15 s for `<state>`, restores the old state, exit 0 (pass) or 1 (fail). Hint with the next command at the end.
- `live-check reload`: reloads automations, so a package change needs no HA restart.
- Access: `.env` line `HA_TOKEN` in `Docker/Home-Assistant/` (long-lived access token, created by the owner in HA *Profile → Security*); HA at `http://192.168.1.2:8123`.
- `--help`, fish completion `completions/live-check.fish`.

## Done-list
- [ ] Unit test with a fake HA (pass, fail, restore, missing token) fails first, then passes
- [ ] `.env.example` has `HA_TOKEN=` (blank), README section "Live check"
- [ ] Real run: `live-check trigger automation.toothbrush_on_at_01_01 switch.ikea_toothbrush on` passes and the plug ends in its old state (after the owner adds the token)
- [ ] The verifier runs the real command, not the builder
- [ ] Smoke test green

## Decisions
- 2026-12-23: token (option A) over reading history afterwards; scope only HA, no general rule (owner: "as you suggest").
- 2026-12-23: Python, like the other HA tests in `tests/` (stdlib only, no build step), not Rust.
- 2026-12-23: one-off check tonight 04:05 that the 03:59 automation fired (history read, no token).
