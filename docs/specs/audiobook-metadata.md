# Audiobooks: complete metadata, author photos, matching series covers

Status: 🔨 built and live 2026-12-17 (spec OK 2026-12-16, all ⭐); photos applied and catch-up applied 2026-12-17 (owner decisions that morning); open: real check on the next series download.

## Why
The importer (`Docker/Audiobook-Requests`, README "Metadata (ABS)") already matches every new book (Audible by ASIN: details, cover, narrators, series, genres) and its authors (description + picture). Gaps measured 2026-12-16:
- 7 of 121 authors have no photo (Audible's author data has none): Erin Morgenstern, David Mitchell, Amor Towles, Carlos Ruiz Zafón, Lev Grossman, Charlotte Perkins Gilman, Dorothee Elmiger.
- EN library: 259 of 487 books never matched (no ASIN, mostly older than the importer): 75 without description, 65 without year, 12 without genre. DE complete.
- Covers come from each book's own edition; nothing keeps a series consistent.

## What
| | Rule |
|---|---|
| Author photo | Audible first (as today); none → Wikidata/Wikipedia portrait (any licence, private use), then Open Library author photo; only a confirmed match of that person (name + a second fact: birth year, a known work, Wikidata link of a book) |
| Series covers | per series: covers from the same publisher/edition line (same Audible series design); a book that does not fit gets the most similar available cover; a new volume gets the cover matching the volumes already there |
| Fields | title, subtitle, authors, narrators, series + number, year, publisher, language, genres, tags, description, ISBN/ASIN, cover |
| Never overwrite | a field changed by hand in Audiobookshelf after the last match (kept per item) |
| When | after every import (extends the importer's match step); one catch-up pass at night over the existing library |
| Catch-up of the 259 | match by title + author; applied only when certain; the uncertain ones listed for the owner (report + Telegram digest), never guessed |

## How it works now (README "After the match")
- First match of an import: ABS's Audible match, then every field fingerprinted (`data/metadata.json`, locked). A release read by another narrator than the requested edition (known at grab time, `data/narrators.json`): no edition cover, the file's narrator put back.
- Any later match: only `PATCH` of fields still as we left them or empty; hand edits, the cover and another release's narrator are never written; only written fields re-fingerprinted.
- Author photo: Wikidata P18 → Wikipedia article image (any licence, private use). Confirmed = the name is a Wikidata label (not an alias) + a book of ours as their work or the birth year after "born"; two confirmed people = none. Open Library photo: used when the person is confirmed the same way. A failed source stops the lookup.
- Series cover: line = publisher of most volumes incl. this one (tie: lowest number); misfit → same book, same format, our narrator first, edition of the line, else a clearly (0.05) more similar cover; only over a cover we recorded and nobody changed; `series-cover.jpg` via temp + rename, retried when a step failed.
- Catch-up: certain = title + author, language, format, our narrator (if known), length ±1 % (unknown narrator ±0.5 %, ≥ ±3 min), one recording; `--apply` PATCHes the empty fields and requires ABS to show the decided ASIN. `scripts/metadata-catchup.sh` → report + digest note.

## Done-list
1. ✅ Tests first: photo fallback order and the identity check, series cover choice, field merge with hand edits kept, certain/uncertain decision for the catch-up; after the review also the wired flows (black-box `test_metadata.py`: first match state, other narrator's release, rematch keeps hand edits, catch-up apply + read back, series cover apply/retry/dry run). Unit 109, black-box 96.
2. 🔨 Dry run of the catch-up 2026-12-17 (after the review's stricter rules): 59 certain, 200 uncertain of 259; sample of 10 waits for the owner's look before `--apply`.
3. 🔨 Real check: 7 authors: confirmed Wikidata photo for all 7; after the owner decision of 2026-12-17 (upload, any licence) 11 photos applied. Series download: pending, none imported since the deploy.
4. ✅ Post-update check 34/34, CUSTOMIZATIONS, README, roadmap; wiki after photos/covers are visible.

## Decisions
- 2026-12-16 owner, all ⭐: second photo source (Wikidata/Wikipedia, then Open Library, confirmed only); series-consistent covers; one-time catch-up of the old books (certain only, uncertain listed); all fields, hand edits kept.
- 2026-12-17 build: catch-up never-matched books fill empty fields only (no record of hand edits for them); series cover only switches when clearly closer (margin 0.05); Open Library photos carry no licence (spec order kept); User-Agent without contact (no personal data). Owner to confirm.
- 2026-12-17 review (independent, `review.md` in the work folder) fixed: hand-edit protection wired into every later write (#1, incl. the release-narrator rule from Atonement/Schachnovelle, both hand fixes survive a rematch); catch-up read back (#2); cover candidates by format + narrator (#3); whole series names (#4); retryable cover apply (#5); partial fingerprints (#6); stricter catch-up (#7); label-only identity, no pen-name photos (#8); the dry run says what apply would do (#11); state lock, no wipe on a parse error (#12). Owner decisions: Open Library photos (now used again) and CC BY credit in ABS (#9, closed 2026-12-17: no credit line); a visual check within one publisher's line (#10, follow-up); Wikipedia image only when it depicts the person (follow-up).
- 2026-12-17 owner (morning): "the auto import needs to figure out correct photos itself. license is no issue for private use." → any licence for author photos (Commons NC/ND/none too), Open Library photos allowed again (order Audible → Wikidata/Wikipedia → Open Library), identity check unchanged, no credit line; importer's ABS user gets upload (`scripts/abs-importer-user.py`, check `abs.user-importer` expects upload True). Applied: 11 authors got a photo. "catch up with old books, yes" → `metadata-catchup.sh --apply`: 59 certain books filled (empty fields only), 0 refused, 200 uncertain untouched. Swiss Family Robinson "as you recommend" → George Guidall's unabridged edition requested (B002V5GSTE); the release filter now matches an author by first and last name, middle parts must not conflict ("Johann Wyss" = "Johann David Wyss", "John A. Smith" != "John B. Smith"), otherwise nothing was grabbed.
