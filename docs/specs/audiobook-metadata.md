# Audiobooks: complete metadata, author photos, matching series covers

Status: 🔨 built and live 2026-12-17 (spec OK 2026-12-16, all ⭐); open: ABS upload permission for photos (owner), catch-up apply after the owner saw the sample, real check on the next series download.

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

## How it works now (README "After the match")
- After each import's match, in the background: field fingerprints → `data/metadata.json`; series cover; author photo for authors still without one.
- Author photo: Wikidata P18 → Wikipedia article image (Commons licence CC0 / PD / CC BY / CC BY-SA only) → Open Library. Confirmed = same name + a book of ours as their work (Wikidata P800/P50, OL works) or the birth year after "born" in the description; two confirmed Wikidata people = none. A source that fails or is busy stops the lookup (no fallback to a lower source).
- Series cover: line = publisher of most other volumes (tie: lowest number); misfit → the same book's Audible edition of that line, else a cover clearly (margin 0.05) more similar than its own; written as `series-cover.jpg`, own cover kept; hand-changed cover kept.
- Catch-up: certain = same title + author, language, our narrator (if known), length ±2 % (≥ ±3 min), one recording; applied as ABS match by ASIN with `overrideDetails` false (empty fields only). `scripts/metadata-catchup.sh` → report + digest note.

## Done-list
1. ✅ Tests first: photo fallback order and the identity check, series cover choice, field merge with hand edits kept, certain/uncertain decision for the catch-up (unit tests 88, each rule checked by breaking it; black-box 90 green).
2. 🔨 Dry run of the catch-up 2026-12-17: 77 certain, 182 uncertain of 259; sample of 10 waits for the owner's look before `--apply`.
3. 🔨 Real check: 7 authors: confirmed Wikidata photo for all 7 (David Mitchell got one from Audible meanwhile), not applied: the importer's ABS user lacks upload (owner decision). Series download: pending, none imported since the deploy.
4. ✅ Post-update check 34/34, CUSTOMIZATIONS, README, roadmap; wiki after photos/covers are visible.

## Decisions
- 2026-12-16 owner, all ⭐: second photo source (Wikidata/Wikipedia, then Open Library, confirmed only); series-consistent covers; one-time catch-up of the old books (certain only, uncertain listed); all fields, hand edits kept.
- 2026-12-17 build: catch-up never-matched books fill empty fields only (no record of hand edits for them); series cover only switches when clearly closer (margin 0.05); Open Library photos carry no licence (spec order kept); User-Agent without contact (no personal data). Owner to confirm.
