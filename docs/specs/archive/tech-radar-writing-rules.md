# Tech Stack: writing rules (hard facts at a glance, comparisons)

## Goal
Every radar entry shows its hard facts at a glance, and entries about AI always say where they stand against Claude (strength and cost), so they are no longer blocks of text. The rules are written down where whoever writes an entry finds them, and the build checks what can be measured.

## Rules (go into `Docker/Tech-Radar/README.md` "Writing entries")
| Part | Rule |
|---|---|
| Summary | 1 line: what it is and what it is for, ≤ 120 characters |
| **At a glance** | 3–6 bullets, one fact per bullet, bold label, ≤ 120 characters, numbers with units (small entries: fewer, never padded) |
| **Compared with** | wherever a fair comparison exists: AI → the older Claude model it matches with its release month ("≈ Claude 3.7 Sonnet, Feb 2025") plus today's Claude Sonnet and Opus with their score; hardware → a known reference; service → what it replaces. Source and date always |
| Cost (AI entries) | cost per 1M tokens (in / out) for ours and today's comparable cloud models, in CHF with the source and date of price and exchange rate; ours is "electricity only", plus fixed costs per month |
| ✅ / ⚠️ | for anything with capabilities (AI, tools): one bullet "Good at", one "Weaker at" |
| Details | numbers that need more room: a small table if the radar renders tables (checked at build), else the linked doc |
| Links | last line, as before (Machines anchor, wiki, related entries, no notes links) |
| Leave out | as before: history, incidents, dates of changes, paths, ports, config details |

## Sample: "AI setup"
```
Our own AI on ai-server: chat, coding help and images, private and free to use.

**At a glance**
- **Chat:** Qwen4-35B-A3B · answers in ~9 s · reads images
- **Code:** Qwen4 in Cline, OpenCode or Aider · precise mode with a planner model
- **Images:** FLUX.2 klein creates (25 s) · Qwen-Image-Edit changes photos (61 s)
- **Speed:** 34–41 tokens/s while writing · 3 chats at once
- **Power:** ~88 W idle · 205–225 W under load

**Compared with Claude** (benchmarks as of Dec 2026)
- **Chat and code:** ≈ Claude 3.5 Sonnet (new), Oct 2024
- **Precise coding:** ≈ Claude 3.7 Sonnet, Feb 2025
- **Overall:** ≈ Claude Sonnet 5.5 at low effort · today: Sonnet 5.5 55, Opus 5.5 59, ours 25 (AA index, max effort)
- **Cost per 1M tokens** (in / out): ours ~CHF 0.02 / ~0.5 (electricity only) · Sonnet 5.5 CHF 1.74 / 8.71 · Opus 5.5 CHF 3.48 / 17.42 · same Qwen4 in Alibaba's cloud CHF 0.05 / 0.31
- **Fixed costs:** power CHF ~5/month with auto-off, ~20/month always on (Claude Pro CHF ~17/month)
- **In short:** about 1¾–2 years behind the best models

- ✅ **Good at:** everyday chat, drafts, private topics, small functions, pictures
- ⚠️ **Weaker at:** hard changes across many files, long tasks (about 2.5× slower than Claude)

**Links:** Benchmarks · Placement vs Claude · AI chat guide · Coding tools guide · Machines · Qwen4 · Flash-Next · Coding clients · Image generation
```

## Sources
`~/HomeLab-AI-Server/docs/benchmarks.md` (GitHub `tomigorn/HomeLab-AI-Server`): 5.1 frontier scores and USD prices (AA index v5, 2026-12-14/17), 5.2–5.3 placement, electricity 27.7 Rp./kWh (ElCom median 2026), USD→CHF 0.871 (ECB 2026-12-16), fixed costs per month; energy 1.7–2.1 Wh per 1,000 generated tokens (measured). Input cost ~CHF 0.02 per 1M is an estimate from the measured prompt speed (680–1,160 tok/s at ~215 W): say "≈" and "estimate".

## Done-list
| # | Item | Verified by | Result |
|---|---|---|---|
| 1 | Writing rules in the Tech-Radar README; the repo `CLAUDE.md` and `claude-config/machines/fastpi.md` point to them | read | ✅ 2026-12-22 |
| 2 | Build check: summary ≤ 120, bullets ≤ 120 characters, `model`-tagged entries have "Compared with" incl. today's Sonnet/Opus and a cost line | test red on the current texts, then green | ✅ red 24 on HEAD, green now |
| 3 | AI setup and every other `model`-tagged entry rewritten; every comparison and price from `benchmarks.md` with date | verifier against the source | ✅ all traced; Flash-Next/Laguna cost est. from speed; Heretic card figures from the AI-Server README |
| 4 | All other entries meet the length limits (over-long bullets split or shortened, no fact lost) | build check over all entries + verifier 10 random vs old text | ✅ 19 entries shortened, 3 got a Details table, 10 checked: no fact lost |
| 5 | Readable on desktop and phone | verifier screenshots: AI setup (desktop + phone), one hardware entry | ✅ shots ai-setup (desktop, phone), ai-server, llama-cpp, image-generation phone |

## Untouched
- Front matter (title, ring, quadrant, tags): positions stay.
- `benchmarks.md` itself (another repo): read only.

## Decisions
- 2026-12-22: owner: hard facts at a short glance, a comparison to Claude ("as strong as Claude Sonnet x.x from <month>"), not a block of text; the rules must make this the default because entries are written automatically.
- 2026-12-22: owner: cost per 1M tokens is required to compare with online deployments.
- 2026-12-22: today's Claude Sonnet and Opus with their score in every AI entry (⭐).
- 2026-12-22: scope: rules + AI entries in full + shortening over-long bullets in all entries (⭐).
- 2026-12-22: spec OK.
- 2026-12-22: owner: the Claude comparison + cost line and their check apply to entries tagged `model` (new tag: AI setup and the text models), not to every `ai`-tagged entry; plumbing entries get a fair "Compared with" only where one exists (⭐).
- 2026-12-22: tables render as HTML tables (probe build); `custom.css` gives them borders and sideways scroll on phones; used for Details in image-generation, llama-cpp, llama-queue.
- 2026-12-22: Strix Halo and Apple Silicon not tagged `model`: they compare with ai-server, not with Claude.
- 2026-12-22 (after done): owner: "≈ Claude …" lines unclear; every comparison says what it compares with both numbers (`as strong as Claude X from <month> (<benchmark> ours vs theirs)`) and the share of today's flagship (`42 % of Opus 5.5`); check and rules follow.
