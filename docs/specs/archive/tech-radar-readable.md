# Tech Stack: readable entries

## Goal
All 81 entries of the Tech Stack radar (`Docker/Tech-Radar/radar/`, https://stack.holy-grail.ch) become easy to scan: what it is in one line, a few labelled facts, links. No history, incidents or config details.

## Shape of every entry
```
<one line: what it is / what it is for>
- **<Label>:** <fact> · <fact>
- ... (3–6 bullets; labels such as Runs on, Used for, Hardware, Power, Why, Instead of)

**Links:** [Machines](https://specs.holy-grail.ch/#<host>) · [<wiki page>](https://wiki.holy-grail.ch/...) · <related radar entry>
```
Sample (ai-server):
```
Local AI box: chat and coding with our own models.
- **Hardware:** Supermicro X10SRA-F · Xeon E5-2673 v4 (20 cores) · 256 GB RAM · RTX 3060 12 GB
- **Drives:** 500 GB system SSD · 1 TB SSD for models · 2 TB HDD for bulk data
- **Power:** ~88 W idle, 220–245 W under AI load
- **Runs:** llama.cpp (models), Open WebUI (chat page)

**Links:** [Machines](https://specs.holy-grail.ch/#ai-server) · [AI chat guide](https://wiki.holy-grail.ch/ai/) · llama.cpp entry
```

| | |
|---|---|
| Leave out | history and incidents (an old cable, fixes), install dates, internal paths, ports, config details: those live in READMEs and notes |
| Keep | what it is, where it runs, what it is used for, numbers that matter (size, power, speed) |
| Links | Machines page with the host anchor (`#fastpi`, `#beefy`, `#tower`, `#ai-server`), the wiki page where one exists, related radar entries. No notes links (notes are owner-only, the radar is also seen by `homelab-users`) |
| Unchanged | front matter: title, ring, quadrant, tags (radar positions stay) |
| How | split over at most 4 helpers (sonnet), each a share of the files, the sample above as the pattern |

## Done-list
| # | Item | Verified by |
|---|---|---|
| 1 | All 81 entries follow the shape; no history, dates or paths left | ✅ `test_readable_shape` over all 81 (red on the old texts, green now); verifier: 10 random entries vs the old text, nothing lost or added |
| 2 | Every link works for the owner | ✅ every link checked against its target: radar entries from the built index, Machines anchors in `Server-Specs/www/index.html`, wiki pages in `Wiki/site/docs` (0 problems) |
| 3 | Radar builds, positions unchanged | ✅ image rebuilt and live, build checks OK, front matter of all 81 identical to before |
| 4 | Readable on desktop and phone | ✅ verifier screenshots: ai-server, llama-cpp (1280), jellyfin (390): bold labels, clickable links, no overflow |

## Decisions
- 2026-12-14: owner: entries are "horrible to read"; incidents such as the old cable do not belong in them; links to the Machines page and relevant docs wanted.
- 2026-12-14: spec OK with all recommendations (shape, leave-out list, links without notes, 4 helpers).
- 2026-12-14: small entries keep only the facts they have (fewer bullets, no Links line when nothing fits) instead of padding; stale status lines (tower burn-in, passed 2026-11-30) removed.
