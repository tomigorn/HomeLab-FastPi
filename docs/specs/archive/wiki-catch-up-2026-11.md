# Wiki catch-up, November 2026

Bring the Holy Grail Guide (`Docker/Wiki`) up to the features added 27 Oct – 24 Nov 2026 (fastpi and beefy repos).

## Done-list
Part A (approved 2026-11-24):
- [x] New page **Report a problem** (`apps/report.md`, About section): report.holy-grail.ch, Jellyfin web link, reasons and what the server does, limits; linked from Help & FAQ and "My request isn't there yet"
- [x] Audiobook requests: Requests menu as sidebar (desktop) / bottom bar (phone); book pages stay in the top menu
- [x] Waiting page: the timer counts up, not down
- [x] Getting started / Help: username and password on one page, reset link valid 10 minutes, one account per email address
- [x] Profile picture: current category list
- [x] What's new entries for all of the above
- [x] Admin guide `access.md`: Report a problem under `streaming-users`, `WG` group row (WG Chores)
- [x] `./build.sh` passes (strict), group tests pass, verifier screenshots of the changed pages

Part B (approved 2026-11-24, beefy features not yet in the wiki):
- [x] B1 Storage retention (on since 2026-11-16): Leaves on / Leaving soon / Keep forever, Leaving soon and Left the server lists in Jellyfin
- [x] B2 Delete early (2026-11-22): button, approvals, 7-day recycle bin, Restore, 10 per week
- [x] B3 Own Collections (2026-11-15): Requests → Collections, search terms, lists show in Jellyfin Collections & Trending
- [x] B4 Manual interaction page (2026-11-15): only in What's new so far; Download anyway after 7 days, Read description
- [x] B5 What's new lines: language block, Finished / Not finished yet filter, Download now night badges, own 4K upscale of old formats

## Decisions
- 2026-11-24: Music (Navidrome, Feishin) not documented yet, also not in the admin guide.
- 2026-11-24: WG group goes into the admin guide.
- 2026-11-24: beefy may be woken to read its READMEs.
- 2026-11-24: part A done and verified (verifier, all items pass).
- 2026-11-24: part B approved (B1–B5), done and verified (verifier, all items pass). Retention page `apps/retention.md` under Watching, visible to everyone; Keep forever and Delete early only for requesters. Manual interaction and Own collections are sections of `apps/requests.md`.
- Nothing to drop: CVE lookup, Miniflux and Tech stack were never in the wiki.
