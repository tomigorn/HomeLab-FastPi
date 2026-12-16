# Audiobooks: complete metadata, author photos, matching series covers

Status: 🔨 building since 2026-12-17 (spec OK 2026-12-16, owner: "as recommended", all ⭐).

## Why
The importer (`Docker/Audiobook-Requests`, README "Metadata (ABS)") already matches every new book (Audible by ASIN: details, cover, narrators, series, genres) and its authors (description + picture). Gaps measured 2026-12-16:
- 7 of 121 authors have no photo (Audible's author data has none): Erin Morgenstern, David Mitchell, Amor Towles, Carlos Ruiz Zafón, Lev Grossman, Charlotte Perkins Gilman, Dorothee Elmiger.
- EN library: 259 of 487 books never matched (no ASIN, mostly older than the importer): 75 without description, 65 without year, 12 without genre. DE complete.
- Covers come from each book's own edition; nothing keeps a series consistent.

## What
| | Rule |
|---|---|
| Author photo | Audible first (as today); none → Wikidata/Wikipedia portrait (free licence), then Open Library author photo; only a confirmed match of that person (name + a second fact: birth year, a known work, Wikidata link of a book) |
| Series covers | per series: covers from the same publisher/edition line (same Audible series design); a book that does not fit gets the most similar available cover; a new volume gets the cover matching the volumes already there |
| Fields | title, subtitle, authors, narrators, series + number, year, publisher, language, genres, tags, description, ISBN/ASIN, cover |
| Never overwrite | a field changed by hand in Audiobookshelf after the last match (kept per item) |
| When | after every import (extends the importer's match step); one catch-up pass at night over the existing library |
| Catch-up of the 259 | match by title + author; applied only when certain; the uncertain ones listed for the owner (report + Telegram digest), never guessed |

## Done-list
1. Tests first: photo fallback order and the identity check, series cover choice, field merge with hand edits kept, certain/uncertain decision for the catch-up.
2. Dry run of the catch-up: certain / uncertain counts, sample of 10 shown to the owner.
3. Real check: a new download of a book in a series gets all fields, a cover matching its series, and its author a photo; the 7 authors above get photos where a confirmed one exists.
4. Post-update check, CUSTOMIZATIONS, README, roadmap, wiki (only if friends notice something).

## Decisions
- 2026-12-16 owner, all ⭐: second photo source (Wikidata/Wikipedia, then Open Library, confirmed only); series-consistent covers; one-time catch-up of the old books (certain only, uncertain listed); all fields, hand edits kept.
