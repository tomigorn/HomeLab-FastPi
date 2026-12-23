# Audiobook problem reports

Status: ✅ live 2026-12-23 (importer, books-proxy page, Telegram notifier; canary browser test 20/20, verifier pass).

## Goal
A listener reports a broken audiobook (chapters, audio, wrong book, metadata, cover) right from the library page; the owner gets a Telegram message and works through the reports on an admin page. Report only: nothing is fixed automatically.

## What
| | Rule |
|---|---|
| Button | "⚠ Report a problem" on every book of the library page `books.holy-grail.ch/_hg/library/` (books-proxy, fastpi); opens `/_hg/report/?item=<ABS item id>` with the book picked. No beefy, no wake |
| ABS item page link | left out: Audiobookshelf has no extension point and is not proxy-injected (README notes it) |
| Report | book (ABS item id, title, author, library) + one reason + note + optional position (chapter or mm:ss) |
| Reasons | chapters wrong or missing · audio broken (gaps, cut off, noise) · wrong book / narrator / language · wrong metadata · wrong cover · other (note required) |
| Limits | note ≤ 1000 characters, position ≤ 20; 5 reports per user per day (local day, deleting gives none back), 1 open report per book (a second one shows the first one's status); admins unlimited |
| Who | the viewer's own ABS account (linked to the Holy Grail login, same rule as the library page) must be allowed to open that book; else 403. Admins = `streaming-admins` (Traefik forward-auth header) |
| Outer gate | stays `streaming-requesters` (books.holy-grail.ch). Today all 4 `streaming-users` are requesters, so every listener gets in; widening it is an SSO policy change (yes first), a follow-up only if a listener without request rights appears |
| Status | open → in progress → fixed / won't fix, with a reply (≤ 500) the reporter sees; the reporter edits or deletes while open (admin back to open unlocks); a new report on the same book once the old one is fixed / won't fix |
| Pages | `/_hg/report/`: form + "Your reports" (own only); admins see every report with status, reply, **Save**. EN/DE by browser language, phone-friendly (390 px) |
| Store + API | importer (Rust): `data/reports.json` (temp + rename, lock); `GET /reports`, `POST /reports`, `/reports/edit`, `/reports/delete`, `/reports/status` (admins), only from books-proxy (peer IP check like `/library`), viewer from `X-authentik-username`; POST needs `Origin: https://books.holy-grail.ch` + JSON |
| Telegram | one message per new report (user, book, reason, first line of the note, link `/_hg/report/`) via `Docker/_global/scripts/notify.sh action`, from a systemd path unit on `data/reports.json` (like beefy's bug-notify); sent ids remembered, a failed send retried on the next change; first run with reports already there marks them as sent |
| Nav | "Report a problem" link next to Library in the injected navbar (`links.js`) |

## Done-list
1. ✅ Tests first, assertions agreed with the owner 2026-12-23: Rust unit `reports.rs` (120 in all), black-box `Reports` (103 in all), `books-proxy/tests` 89 (report, library, links, nginx), `scripts/test_report_notify.sh` 21.
2. ✅ Real user path, `scripts/report-browser-test.sh` (canary in `streaming-requesters`, own ABS account limited to EN): report from the library page, Open under "Your reports", own list only. Screenshots 1280 + 390.
3. ✅ Admin view (canary temporarily in `streaming-admins`, removed after): report listed with reporter, set to Fixed + reply; reporter sees Fixed + reply, no Edit/Delete.
4. ✅ Refusals through the edge in the canary session: DE book → 403, duplicate → 409 with status, no Origin → 403, 6th of the day → 429.
5. ✅ Telegram: 5 test reports → 5 `oob-alert: sent`, no duplicate ids; status change and cleanup sent nothing.
6. ✅ Canary reports removed (0 left), canary groupless and disabled; post-update 30/30 (`books.report`, `books.report-notify`, `importer.reports-*`); smoke test: see the reply of 2026-12-23.
7. ✅ README "Problem reports", CUSTOMIZATIONS, roadmap, wiki (`apps/report.md` Audiobooks + What's new), `build.sh`.

## Untouched
- report.holy-grail.ch and everything on beefy (film/episode reports, bug reports).
- Audiobookshelf itself (no patch, no injection), ABR, the request limit and release policy.
- Authentik groups, apps and policy bindings; Traefik routes (books.holy-grail.ch already reaches books-proxy).

## Decisions
- 2026-12-23 owner: spec OK ("ok to build").
- 2026-12-23 owner, all ⭐ ("as you suggest"): button on the books.holy-grail.ch library page (fastpi, no beefy wake); report = book + reason list + note + optional position, report only (no automatic fixes), limits as the film site (5/day, 1 open per book); anyone whose ABS account may open the book, admins see all; Telegram per report + admin page with status and reply.
- 2026-12-23 build note: the outer gate stays `streaming-requesters` (all current listeners are in it, checked in Authentik); no SSO change.
- 2026-12-23 owner, test assertions ("as you suggest"): new report allowed after fixed / won't fix; admin back to open unlocks editing; notifier marks existing reports as sent on first install; canary gets an ABS account (EN only).
- 2026-12-23 build: the browser test found the importer OOM-killed (64 MB) by a burst of library cover requests (each copied the whole ABS cache); fixed by sharing the cache (`Arc`), checked with the browser test after a cold restart (no OOM). The canary may join `streaming-admins` through `canary-groups.sh` (allow-list widened; only tests that remove it again).
- 2026-12-23 follow-up: the library and report pages say "Could not load (401)" without an ABR session (someone who never opened books.holy-grail.ch itself); a redirect to the ABR login would fix both.
