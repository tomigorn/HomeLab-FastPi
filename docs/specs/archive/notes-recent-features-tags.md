# Notes: features in "Recently changed", broad tags

Status: ✅ built and live 2026-12-18 (owner OK 2026-12-18, all ⭐).

## Goal
https://notes.holy-grail.ch/recent/ shows every feature we work on, not only notes pages, and every row and page carries a broad tag, so the overview says at a glance what an entry is about.

## Done-list
| # | What | Verified by |
|---|---|---|
| 1 | ✅ `/recent` also lists features: one row per feature line in a repo roadmap that was added or changed status (📋 → 🔨 → ⏸️ → ✅ / 🗑️), date of that commit, status icon, feature name, link to the roadmap copy page; mixed with the page rows, newest first, 40 rows (was 20) | `Notes/tests` (fixture repos with roadmap history); screenshot |
| 2 | ✅ Roadmap sources: fastpi, tower, landingpage, claude-config (today) + AI server (`~/HomeLab-AI-Server`) + beefy. ⭐ beefy through a read-only clone of `tomigorn/HomeLab-BeefyServer` from GitHub in `~/.cache/notes-roadmaps/` (pushed state; beefy is never woken for it) | real build; the beefy rows appear after a push |
| 3 | ✅ Tags with MkDocs Material's built-in `tags` plugin: chips on every page, a **Tags** page (one section per tag, its pages) in the menu | screenshot of a page and the Tags page |
| 4 | ✅ Tags set automatically by `Docker/Notes/tags.conf` (path glob or title word → tag), applied by a MkDocs hook at build; a page's own `tags:` front matter wins; no notes file is rewritten | tests for the rules; build |
| 5 | ✅ Tag list: Video streaming · Audiobooks & music · Downloads · AI server · Edge & security · Hosts & hardware · Smart home · Docs & research · Claude & batches; a feature row gets its tag from its repo + words in the name (beefy media → Video streaming / Downloads, ai-server → AI server, …); no match → no chip | tests; screenshot of `/recent` |
| 6 | ✅ `/recent` shows the tags as chips in their own column, each linking to its section on the Tags page | screenshot desktop + phone |
| 7 | ✅ Docs: `Docker/Notes/README.md` (sources, tags.conf, how to tag a page), roadmap | read through |

Verifier screenshots (≤ 5) from the built files (`file://…/notes/www/`, as the browser tool README says for notes; a canary login would need an SSO user binding): `/recent` desktop, `/recent` phone, the Tags page, one page with its chips.

Results 2026-12-18:
- Tests: `tests/test_tags.py` 12, `tests/gen-pages.sh`, `check-format.sh`, `build-rerun.sh` pass; strict build passes.
- Verifier: `/recent` 1280 + 390 px, Tags page, a page with chips ✅; first run found 5 of 9 chip links without an anchor (Material keeps a double hyphen where `&` is dropped) → slug fixed, recheck 0 missing.
- `/recent`: 40 rows, 23 features from fastpi, ai-server, beefy, tower; every row tagged.

## Untouched
- The notes pages themselves (no front matter added by the build), their URLs and the menu apart from the new Tags entry.
- The other generated pages (batches, reports, roadmap copies, open questions, due dates).

## Decisions
- 2026-12-18 (owner, all ⭐): features from repo roadmaps in `/recent`; Material tags plugin; automatic tags from rules with a front-matter override; the tag list above.
- 2026-12-18: beefy's roadmap read from GitHub (pushed state), not over ssh: the notes build must never wake beefy.
- 2026-12-18: `/recent` is generated in Python (`tags/recent.py`, was bash in `gen-pages.sh`): it shares the tag rules with the MkDocs hook, which MkDocs only runs as Python.
- 2026-12-18: Claude's research pages (`claude/research-*`) are tagged Docs & research, not Claude & batches.
