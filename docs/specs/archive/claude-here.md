# claude-here: start a browser-reachable Claude session in any allowed folder

Status: ✅ done 2026-11-25 (commits 4f7e577 8ea9ad6 36b87ea); both live units on the template (fastpi 12:59, fastpi-batch last step of the build chat); owner opened fastpi-landingpage.
Folder: `~/Projects/Server/3-Claude-Remote-Control/` (the doc `Server/3-Claude-Remote-Control.md` moves in as its README).

## Goal
One command starts a Claude Code Remote Control session on fastpi in a chosen folder and mode, reachable from claude.ai/code and the phone, independent of any chat (survives `/clear`). Claude can run it too ("start a chat in ~/landingpage").

```
claude-here ~/landingpage            # auto mode (default)
claude-here ~/Projects batch         # bypass mode, no questions to the owner
claude-here --list                   # running sessions: folder, mode, since, idle
claude-here --stop landingpage
```

## How
- systemd user template `claude-remote@.service`; the instance name encodes folder + mode (`systemd-escape`), e.g. `claude-remote@auto:-home-pi-landingpage`.
- ExecStart: `claude remote-control --name <host>-<folder>[-batch] --permission-mode <auto|bypassPermissions>`, same PATH, Restart and memory limits as today's units (MemoryHigh 1500M, MemoryMax 2G).
- **Batch mode** adds `--settings <file>` (read-only to sessions, outside any repo they can write) with `permissions.deny: ["AskUserQuestion"]`: the session cannot ask, decisions go into the batch report (batch rules).
- **Allowlist** (one file, the script refuses anything else, `~` included except the existing home instance): `~/Projects`, `~/landingpage`, `~/notes`, `~/batch`, `~/Documents/development/*`, `~/HomeLab-Unraid-Tower`.
- **Auto-stop:** auto mode after 8 h without activity; batch mode after its batch report (the batch writes a stop marker) or at the latest 10:00. A small timer checks every 15 min. The two always-on instances (`~` auto, `~/batch` batch) are exempt from the idle stop.
- **Always reachable (owner 2026-11-25):** the `~` auto instance (`fastpi`) and the `~/batch` instance (`fastpi-batch`) stay enabled at boot, `Restart=always`, never auto-stopped, never stoppable with `claude-here --stop` (refused with a hint). Migration goes one at a time (`fastpi-batch` first, then `fastpi`), each new instance confirmed listed before the old unit is disabled, so one entry point is always up.
- The two existing units become template instances: `~` auto (name `fastpi`, unchanged) and `~/batch` batch (name `fastpi-batch`, unchanged); the 04:00 restart timer restarts every instance once no session is busy.

## Done-list
| # | Item | Verified by |
|---|---|---|
| 1 | `claude-here` script (bash), `--help`, next-command hints, bash tab completion (folders from the allowlist, modes, running instances) | `--help`; tests |
| 2 | Allowlist enforced: path outside → refused with a hint, symlink tricks resolved (`realpath`) | tests with fixture paths |
| 3 | Template unit + instance naming; start, `--list`, `--stop` | tests (systemctl stubbed) + real run |
| 4 | Batch mode: bypass + settings file denying `AskUserQuestion`; settings file not writable by sessions | real run: a batch session cannot ask (tool denied), cannot edit the settings file |
| 5 | Auto-stop timer: idle 8 h (auto), report marker or 10:00 (batch); always-on instances exempt | tests with fake clock; real run with a short idle value |
| 6 | Existing `claude-remote` and `claude-remote-batch` migrated to the template one at a time, same session names, enabled at boot, never auto-stopped, `--stop` refuses them; 04:00 restart covers all instances | both names listed in claude.ai/code during and after the migration; `--stop fastpi` refused; restart timer dry run |
| 7 | Real path: `claude-here ~/landingpage` → session "fastpi-landingpage" in claude.ai/code, `pwd` there = `~/landingpage`; `--stop` removes it | verifier (owner opens the browser once ✋) |
| 8 | Docs: README in the folder (commands, modes, allowlist, auto-stop), `Server/6-Night-Schedule` row for the timer, CLAUDE.md/machine notes where sessions are started | files |

## Decisions
- 2026-11-25 owner "⭐ all": allowlist only; auto-stop (auto 8 h idle, batch after report or 10:00); migrate both existing units to the template; batch mode loads the no-asking rule.
- 2026-11-25 owner: something must always be reachable from claude.ai → `fastpi` and `fastpi-batch` always on, protected from stop and idle stop, migrated one at a time.
- Mechanism for "no asking": `--settings` with `AskUserQuestion` denied (deterministic), not only an instruction.

- 2026-11-25 build: one Remote Control per folder ("already served … Stop it first"), so a new instance can't be listed before the old one stops: migration = switch one folder at a time, the other entry point stays up (README "Migration"). Cutovers not done yet: old `fastpi` was busy, old `fastpi-batch` hosts the build session.
- 2026-11-25 build: Remote Control refuses an untrusted folder; `claude-here` checks `hasTrustDialogAccepted` (repo root) read-only and refuses with the fix. `~/landingpage` trusted via the documented `~/.claude.json` key (backup first).
- 2026-11-25 build: start check (stops a crash-looping start), `--done` marker for batches, fish completion untested (fish not installed).

## Untouched
- claude-config permission lists (allow/ask/deny): unchanged; the batch deny lives in the per-mode settings file.
- Cloud sessions, scheduled tasks.

## Risks
- Migrating the two live units drops current Remote Control sessions for a moment: done when no session is busy (the restart script's check), never during a batch.
- Bypass mode is powerful: allowlist + 10:00 stop + no-ask settings limit it; the hooks (bash-prompt-guard, mac-guard, subagent-cap) still run.
