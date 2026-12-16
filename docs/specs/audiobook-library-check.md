# Audiobook requests: check the library first

Status: ✅ live 2026-12-17 (README "Library check"); open: item 4's Audiobookshelf half with a real ABS account.

## Goal
Before anyone requests an audiobook, it is checked against our Audiobookshelf libraries. The same book in the same language already there: the request page says "already in the library" with a link instead of a request button, and the request itself is refused.

## Today (read 2026-12-16)
ABR 1.11.0 `abs_book_exists`: ABS search by ASIN, else by title; "exists" = exactly the same normalised title and one matching author; no language check, no link, only the button is disabled (the API still takes a request), at most 25 results per page checked. 259 of 487 EN books have no ASIN.

## What
| | Rule |
|---|---|
| Same book | same ASIN, or same ISBN, or the same title ignoring subtitle, "(Unabridged)/(Ungekürzt)" and a series prefix, plus at least one matching author |
| Same language | always required: the item's language field, else its library (EN / DE / Other) |
| Other narrator / year / edition | counts as the same book: blocked; the hint names the narrator of the copy we have |
| Abridged | only an abridged copy in the library: an unabridged request is allowed; the reverse is blocked |
| Page | search results and the book page in ABR (books.holy-grail.ch): "already in the library" badge with a link instead of the request button, via the proxy's existing script injection (`books-proxy/www/`) |
| Link | the book in Audiobookshelf when the viewer's ABS account may open it, else our library page `/_hg/library/` at the book |
| Server side | the books proxy asks the importer before `POST /api/requests/{asin}` (and manual requests); same book → 409 with the same text; ABR never receives it |
| Admins | may still request after a confirmation (e.g. to replace a bad copy) |
| Check source | the importer (already reads every language library for ABR's ABS URL): one function used by the page and the block |

## Done-list
1. ✅ Tests first (importer, Rust): same/different book per rule above (ASIN, ISBN, title variants, author, language, abridged), incl. a book without ASIN. (`owned.rs` 13 tests, black-box `LibraryCheck*` 11)
2. ✅ Page: as a normal user (canary in `streaming-requesters`): a book we have in that language shows the badge + link and no request button; the same title in another language is requestable; screenshots 1280 and 390 px. (2026-12-17: The Hunger Games EN badge, Tödliche Spiele DE requestable)
3. ✅ Block: a direct `POST` for an owned book as a normal user → refused (409), nothing in ABR; as admin with confirmation → allowed. (canary session: API 409, htmx + manual toast, manual API 409, 0 requests created; admin: through the proxy with `streaming-admins`, 409 without, past the gate with `confirm_owned=1`, no request created: no ABR session)
4. 🔶 Link opens the book in Audiobookshelf for a user with access, our library page otherwise (real login). (library page: real canary login ✅; Audiobookshelf link: unit + black-box only, the canary has no ABS account)
5. ✅ README, CUSTOMIZATIONS + post-update check, roadmap; wiki only if friends see something new (they do: the badge) → wiki "Audiobooks" + What's new.

## Untouched
- Requests for books we do not have, quota and the release policy (language, author, M4B).
- ABR itself (no patch inside the container), Audiobookshelf.

## Decisions
- 2026-12-16 owner: spec OK, start now.
- 2026-12-16 owner, all ⭐: match by ASIN / ISBN / normalised title + author, same language required; other narrators and editions count as the same book; unabridged allowed when only abridged exists; blocked on the page and server side; link to Audiobookshelf or our library page; admins may override after confirming.
- 2026-12-17 build: admin = Holy Grail group `streaming-admins` from Traefik's forward-auth header (what books-proxy sees; same signal as the admin-only download buttons). Manual requests count as English (the release policy's default). ABR's own title-only "downloaded" check switched off (it ignores language and marks books for good). Audible down or ABS down: not checked, only the limit.
