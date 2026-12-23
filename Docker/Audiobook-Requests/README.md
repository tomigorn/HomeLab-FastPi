# Audiobook-Requests

Request audiobooks (AudioBookRequest), find them on MyAnonamouse (Prowlarr in `mouse`), copy finished downloads into Audiobookshelf.

- **URL:** https://books.holy-grail.ch (public via the Cloudflare tunnel like Seerr, Holy Grail forward auth + ABR OIDC login, group `streaming-requesters`); navbar link "Movies / Series" → Seerr
- **Roles:** `streaming-admins` = ABR admin, `streaming-requesters` = trusted: every request downloads at once (owner 2026-10-26)
- **Limit:** 5 books per rolling 7 days per person, admins too; the 6th shows ABR's error toast "Limit reached" (API: HTTP 429)
  - deleted requests keep counting (importer ledger `data/quota.json`, filled every minute and on each request); the download buttons that skip a request (wishlist auto-download, API auto-download/download/refresh) are admin only (books-proxy, 403)

## Flow

```
Traefik ──► books-proxy (nginx, .6: Seerr link, request limit via importer /quota) ──► ABR (audiobookrequest, .4)
ABR ── search ──► importer /prowlarr (release policy) ──► prowlarr-gate :9697 ──► prowlarr_mouse 127.0.0.1:9696 (gluetun netns) ──► MAM
ABR grab ──► Prowlarr ──► qbittorrent_mouse, category abr (/downloads/complete, keeps seeding)
ABR webhook onSuccessfulDownload ──► importer /abr (hash, ASIN, title, authors, release title)
importer: torrent complete ──► COPY to library LANG/Author/[Series]/NN - Title ──► M4b-Auto-Merge (several MP3 or M4B parts → one chaptered M4B) ──► ABS scan ──► ABS Audible match (details, cover, authors + image)
```

| Container | uid | Network | Job |
|---|---|---|---|
| `audiobookrequest` | 65055 | `egress`, `traefik_mouse` 10.24.25.4 | request UI (markbeep/audiobookrequest, digest-pinned) |
| `audiobook-importer` | 65056 (+1100) | `egress`, `traefik_mouse` 10.24.25.5 | `importer/rust/` (Rust, static binary in a `scratch` image `audiobook-importer:local`, see "Rust importer"); callers checked by peer IP (`CALLERS`/`POST_CALLERS`, else 403): `/quota`, `/gate` (GET and POST), `/owned`, `/my-quota`, `/all-requests`, `/library*`, `/sizes` only from books-proxy; `/counts` (`{"open":n,"failed":n}` per requested book, for the Activity page) only from Traefik 10.24.25.3 (`TRAEFIK_IP`); `GET /prowlarr/torrent`, `POST /abr`, `POST /prowlarr/*` only from ABR; POST bodies over 1 MB → 413 |
| `books-proxy` | 65058 | `traefik_mouse` 10.24.25.6 | `books-proxy/` (nginx-unprivileged, digest-pinned): injects `www/links.js`, the requests bar (`www/bar/`, `www/mam.js`), `www/sizes.js`, `www/nav.js` and `www/owned.js` before `</head>` ("Movies / Series" next to Wishlist, else a small fixed bar; survives ABR updates), every request endpoint asks the importer's `/gate` first (library check + limit, see "Library check"); admits only Traefik (10.24.25.3) and itself (127.0.0.1), every other peer 403, so the `X-authentik-*` headers it trusts always come from Traefik's forward auth |

## Release policy (`importer/rust/src/ranking.rs`, owner's order 2026-10-26, author + narrator 2026-11-02)

ABR has no language, abridged, author or VIP setting, searches by title only and ranks FLAC above M4B itself, so its Prowlarr URL is the importer's pass-through, which filters, ranks and hands ABR **only the winner** (ABR grabs its first result).

| | Rule |
|---|---|
| filter | one of the book's authors (MAM title "… by Author, Author [ENG / …]"; case, accents, punctuation, spaces ignored; first + last name must match, a middle name on only one side is fine, two different middle names/initials are not: "A." = "Anne", "A." != "B."): no match = nothing downloads, the request stays open for a manual pick (importer log `no release by …, no automatic grab`) |
| filter | requested language only (default EN), no fallback: nothing matches = nothing downloads, the request stays open |
| filter | at least 1 seeder |
| 1 | requested abridgement first (unabridged by default; abridged only when no unabridged release exists) |
| 2 | requested narrator first (preference, not a filter) |
| 3 | M4B before FLAC / MP3 |
| 4 | VIP / freeleech before normal |
| 5 | newest upload |

Per request: language and abridged come from the Audible edition picked in ABR (German book = region `de` on the search page, German edition); authors and narrators from ABR's request (every request with that title), Audible as fallback; unknown authors = no author filter. Narrator: Prowlarr's MAM results carry no narrator, so the pass-through runs the same search once more with the narrator's name added (MAM's search also matches narrators, at most 2 narrators = 2 extra searches per request search); releases in both are the narrator's. Example: "Sense and Sensibility" (Karen Savage edition) picks Karen Savage's M4B, not Rosamund Pike's newer one, and drops Joanna Trollope's book of the same name.

Freeleech wedges (owner 2026-10-26): Prowlarr adds `fl=1` to every grab that is not free for us already (freeleech, personal freeleech, VIP-free for a VIP user: skipped, no wedge). If a wedge grab fails (e.g. none left), the pass-through switches the wedge off for one retry as a normal download and back on. ABR's second `.torrent` fetch (for the hash) is answered from qBittorrent (`/torrent?guid=` → `torrents/export`), so a grab never hits MAM twice. Grabs pass one at a time; the one new `abr` torrent each grab adds (polled up to 10 s) is remembered for its guid (1 h). No single new torrent (a MAM duplicate, or two new at once) → that guid's `/torrent` answers 404, never another book's file. The poll works on a copy of the jobs and merges it back, so the webhook and `/counts` never wait for qBittorrent calls or copies.

## All requests page

`https://books.holy-grail.ch/_hg/requests/` (link "All requests" in ABR's navbar), read-only, same login as ABR: everyone's requests with **who requested** (owner 2026-10-27), date, size, cover and status (open / downloading / in library); sort newest / largest / smallest. Data: importer `GET /all-requests` (ABR's request list + the importer's job states + sizes), served by books-proxy as `/_hg/requests/data.json` (ABR session needed, like the bar); page in ABR's theme (`books-proxy/www/requests/`).

## Sizes on ABR's lists

ABR's Requests and Downloaded tabs get a **Size** column after "Length (hrs)"; clicking it sorts largest → smallest → ABR's order (remembered per browser). `books-proxy/www/sizes.js` (injected) only adds cells and re-orders the existing rows, so ABR's htmx buttons keep working; after an htmx swap it re-applies. Size per ASIN: the Audiobookshelf item (after import and merge), else the qBittorrent torrent while it downloads; `–` = unknown (no ASIN in ABS, or a book the viewer's ABS account may not see: same rules as the Library page, also for the All requests page). Data: importer `GET /sizes` (viewer = `X-authentik-username`) → `/_hg/sizes.json` (ABR session needed).

## Library page

`https://books.holy-grail.ch/_hg/library/` (link "Library" in ABR's navbar, next to All requests): every Audiobookshelf book **the viewer's own ABS account may open** (its library access, explicit flag, tag rules; root/admin all), with cover, title, author, narrator, series, length, size, added date, library and "Open in Audiobookshelf". Search (title, author, narrator, series), sort (newest, title, author, largest, smallest, longest), library filter; one column on phones.

Placement: a books-proxy page under `/_hg/` like All requests, not inside ABR: ABR has no extension point, a page of our own survives ABR updates, and the nav link comes from the same `links.js` injection.

| Part | Where |
|---|---|
| data | importer `GET /library` (viewer = `X-authentik-username`, set by Traefik forward auth; ABS username = the same Holy Grail `preferred_username`, matched exactly, only ABS accounts linked to the Holy Grail login (`hasOpenIDLink`), never the root account; a local ABS account counts as no account) → `/_hg/library/data.json`; covers `GET /library-cover/<id>` (only items the viewer may see, 240 px webp) → `/_hg/library/cover/<id>`. Both need an ABR session (`auth_request`) |
| ABS access | importer's key `audiobook-importer` (ABS admin, GET only here): `/api/libraries`, `/api/libraries/<id>/items?minified=1`, `/api/users` (permissions; tokens and mails never leave the importer); cached 5 min (users 1 min). Keys never reach the browser |
| no ABS account yet | the page says to open Audiobookshelf once (Holy Grail login creates it) |
| page | `books-proxy/www/library/` (`index.html`, `library.js`) |

## Library check

Before a request: is the same book already in Audiobookshelf **in the same language**? Then the book card shows **✓ In library** with a link instead of the request button, and the request itself is refused (owner 2026-12-16, [spec](../../docs/specs/audiobook-library-check.md)). One function for both: `importer/rust/src/owned.rs`.

| | Rule |
|---|---|
| same book | same ASIN, or same ISBN (10 = 13), or same title + at least one author (case, accents, punctuation ignored; an author's " - Übersetzer" role dropped) |
| title | the subtitle, "(Unabridged)", "(Ungekürzt)", "(Gekürzt)", a trailing "(…)" and a series prefix ("Mistborn: …", "Die Tribute von Panem 1. …", "… , Book 1 - …") are ignored; "Mistborn: A" never matches "Mistborn: B" |
| language | always the same: the item's language field, else its library folder EN / DE / Other (else "[EN]"/"[DE]" in the name); the request's language = its Audible edition; manual requests count as English (release policy default) |
| narrator, year, edition | ignored: another narrator is the same book; the hint names the narrator of our copy |
| abridged | only an abridged copy here: an unabridged request passes; every other mix is blocked |
| unknown | Audible has no product for the ASIN, or ABS is down: not checked, only the limit applies (log `owned check: … not checked`) |

| Part | Where |
|---|---|
| page | `books-proxy/www/owned.js` (injected last): every `.book-card` (search, home, recommendations) with `hx-post="/request/hx-add/<ASIN>"`; asks `/_hg/owned.json?asin=…` (≤ 60 per call, again after htmx swaps); owned = button hidden, badge + "Already in the library (EN), read by …" with **Open**; EN/DE by browser language |
| link | the book in Audiobookshelf (new tab) when the viewer's ABS account may open it (same rules as the Library page), else `/_hg/library/?q=<title>` (the Library page fills its search from `?q=`) |
| data | importer `GET /owned?asin=` (viewer = `X-authentik-username`) → `{"admin": bool, "books": {asin: {owned, id, title, narrator, language, library, link, abs, text}}}`; Audible products cached 24 h (a miss 10 min), ABS listing 5 min (a book imported a moment ago may pass for up to 5 min) |
| block | books-proxy before ABR: `POST /request/hx-add/<ASIN>`, `POST /api/requests/<ASIN>` → `auth_request /_gate` (importer `GET /gate`, `X-Original-URI`); `POST /api/requests/manual`, `POST /search/manual/hx-add` (book in the body) → `njs/gate.js` (`js_content`) posts the body to the importer `POST /gate`, then `internalRedirect @abr`; an edit of a manual request (`?id=`) is not checked |
| answers | `/gate`: 204 pass, 401 + `X-Owned-Json` (ASCII JSON string) = owned, 403 = limit. books-proxy: API → **409** `{"detail":"Already in the library: <title> (<LANG>), read by <narrator>."}`, htmx → ABR's error toast with the same text; ABR never sees the request |
| admins | Holy Grail group `streaming-admins` (`X-authentik-groups` from Traefik's forward auth, the same signal as the admin-only download buttons): the card has **Request anyway** → browser confirmation → `POST /request/hx-add/<ASIN>?confirm_owned=1`; the importer lets that one through (log `(admin) requests anyway`); the flag does nothing for anyone else |
| deploy | importer: "Rust importer" deploy line; books-proxy: `docker compose up -d books-proxy` (mounts `books-proxy/njs` at `/etc/nginx/njs`, `load_module` njs from the stock image); config test first: `bash /usr/local/libexec/fastpi/ctest.sh -v $PWD/books-proxy/nginx.conf:/etc/nginx/nginx.conf -v $PWD/books-proxy/njs:/etc/nginx/njs -v $PWD/books-proxy/www:/srv/www --entrypoint nginx <books-proxy image> -t` |
| display | `owned.js` asks `/_hg/owned.json` per request with an 8 s timeout and 2 retries (1 s, 3 s backoff); cards added later (htmx swaps, pagination) are picked up by its MutationObserver; after the last failure nothing is hidden (the 409 stays the safety net) and one console warning is logged. `www` is a read-only bind mount: a JS change needs no recreate |
| ABR's own check | off (`abr-setup.py`: `check-downloaded false`): it matched title + author without language and disabled the button for good in ABR's DB |
| tests | Rust unit `owned.rs` (every rule row) + `http.rs`; black-box `LibraryCheck*` in `importer/tests/blackbox/test_http.py`; `books-proxy/tests/owned.test.mjs`, `gate.test.mjs` (njs handler + nginx wiring), `library.test.mjs` (`?q=`) |

## Problem reports

`https://books.holy-grail.ch/_hg/report/` ([spec](../../docs/specs/archive/audiobook-problem-reports.md), 2026-12-23): a listener reports a broken audiobook, the owner gets a Telegram message and answers on the same page. Report only, nothing is fixed automatically.

| | |
|---|---|
| Entry | "⚠ Report a problem" on every book of the Library page (`?item=<ABS id>` picks it), "Report a problem" in the navbar (`links.js`, Library page); none inside Audiobookshelf (no extension point, not proxy-injected) |
| Report | book + reason (chapters · audio broken · wrong book/narrator/language · wrong details · wrong cover · other) + note (≤ 1000, required for Other) + where (≤ 20, optional) |
| Who | the viewer's own ABS account (linked to Holy Grail, same rule as the Library page) must be able to open the book, else 403; outer gate `streaming-requesters` as for all of books.holy-grail.ch. Admins = `streaming-admins` |
| Limits | 5 per user per local day (deleting gives none back), 1 open / in progress report per book (409 with its status); admins unlimited |
| Status | open → in progress → fixed / won't fix + reply (≤ 500) the reporter sees; the reporter edits or deletes only while open (admin back to open unlocks) |
| Page | `books-proxy/www/report/` (EN/DE by browser language): form + "Your reports"; admins "All reports" with status, reply, **Save** |
| API | importer `GET /reports`, `POST /reports`, `/reports/edit`, `/reports/delete`, `/reports/status` (admins), only from books-proxy; POST needs `Origin: https://books.holy-grail.ch` + JSON, body ≤ 16 KiB; book details come from ABS. books-proxy: `/_hg/report/api/reports[/edit\|delete\|status]` behind the ABR session |
| Store | `data/reports.json` (`REPORTS`, temp + rename, one lock); unreadable = 500, never overwritten |
| Telegram | `abr-report-notify.path` (change of `data/reports.json`) → `abr-report-notify.service` (root, sandboxed) runs the root-owned copy `/usr/local/lib/abr-report-notify/report-notify.sh`: reads the file, sends as `pi` through `_global/scripts/notify.sh action`; sent ids in `/var/lib/abr-report-notify/seen`, a failed send is retried on the next change; first run marks existing reports as sent; reports by `canary-test` start with 🧪 (browser test) |

| Task | Command (in `Docker/Audiobook-Requests/`) |
|---|---|
| Install notifier | `sudo install -d -m 0755 /usr/local/lib/abr-report-notify && sudo install -m 0755 scripts/report-notify.sh /usr/local/lib/abr-report-notify/ && sudo install -m 0644 systemd/abr-report-notify.path systemd/abr-report-notify.service /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now abr-report-notify.path` (again after every change of the script) |
| List | `sudo jq '.reports[] \| {id, status, user, title, reason, note}' data/reports.json` |
| Tests | Rust unit `reports.rs`; black-box `Reports` in `importer/tests/blackbox/test_http.py`; `books-proxy/tests/report.test.mjs`, `library.test.mjs`, `links.test.mjs`; `bash scripts/test_report_notify.sh` |
| Browser test | `bash scripts/report-browser-test.sh` (signed-in canary: report, refusals, admin + reporter view; canary keeps an ABS account limited to EN via `scripts/abs-canary.py`; cleans up its reports, groups, disables it; sends 5 Telegram messages); screenshots `~/.cache/claude-work/report-browser-test/` |
| Log | `docker logs audiobook-importer 2>&1 \| grep report`; `journalctl -u abr-report-notify.service` |
| Check | `../_global/scripts/post-update-check.sh Audiobook-Requests` (`books.report`, `books.report-notify`, `importer.reports-*`) |

## Navigation bar (phone bottom bar, desktop sidebar)

`books-proxy/www/nav.js` (injected after `sizes.js`): Seerr's phone bar (Discover, Movies, Series, Audiobooks active, Manual interaction, Collections, Requests) below 1024 px (Seerr's `lg`), same icons and colours (active icon filled), icons only like Seerr (labels visually hidden, kept for screen readers and as tooltips), EN/DE by browser language, not on `/login`, `/auth`, `/init`; body gets bottom padding, `z-index` 40 stays under ABR's modals. From 1024 px the same links are Seerr's left sidebar (16 rem, Seerr's gradient and purple active style, logo block "Audiobooks" / "Hörbücher" with a book icon, labels visible); the body shifts right by 16 rem, the sidebar starts below the indexer bar like Seerr's (`html.ib-on`: `top: var(--ib-h)`; 7 rem logo block, first entry 2 rem below, so Discover / Series sit at 172 / 284 px on both sites), so switching between the sites moves nothing. No Manual count: Seerr's `/_download-now/manual/count` needs Seerr's session cookie, not available on books.holy-grail.ch.

## Tab icon

Our favicon set instead of ABR's dark gift box: purple gradient circle (sidebar logo colours `#4f46e5` → `#9333ea`) with the white book-open glyph; at ≤ 24 px a simpler two-page glyph (media query in the SVG). Seerr has the same purple orb style.

| Part | Where |
|---|---|
| files | `books-proxy/www/icons/`: `favicon.svg` (master), `favicon-16x16.png`, `favicon-32x32.png`, `favicon.ico` (16/32/48), `apple-touch-icon.png` (180, square for iOS), `android-chrome-{192,512}.png`, `site.webmanifest` ("Audiobooks") |
| served | `books-proxy/nginx.conf`: `location =` for every icon URL ABR's `BaseLayout.jinja` links (`/static/favicon.svg`, `-32x32.png`, `-16x16.png`, `apple-touch-icon.png`, `site.webmanifest`) and `/favicon.ico`; 1 h cache (ABR's `?v=` only changes with ABR); android icons via `/_hg/icons/` |
| page links | `sub_filter` rewrites the 5 `/static/…?v=` icon links to `/_hg/icons/…?hg=1&v=…`: ABR serves its own icons with `max-age=31536000`, so a browser that saw them keeps the old icon under the old URL. Bump `hg=` when the icons change |
| PNGs / ICO | rendered from `favicon.svg` with headless Chromium (apple icon: same SVG with a square background), ICO packed with Pillow |
| tests | `books-proxy/tests/icons.test.mjs` (files, sizes, nginx locations), `bash books-proxy/tests/icons-live.sh` (running proxy: our bytes, types, not ABR's, the page links nothing else) |

## Requests bar

The bar Seerr has (requests.holy-grail.ch), on every ABR page and the All requests page. Only after login: Traefik forward auth covers `/_hg/bar/*` (no Holy Grail session → 302 to sso), and books-proxy asks ABR `GET /api/users/me` with the caller's cookie (`auth_request`; no ABR session → 401). `bar-early.js` (injected first, render-blocking) reserves the bar's strip before the first paint, so the page does not drop when the bar arrives; `bar.js` draws nothing until `usage.json` answers 200 (the strip stays empty and dark meanwhile), never on `/login`, `/auth/*`, `/init`; a later 401/redirect removes it.

| Chip | Source |
|---|---|
| MyAnonamouse `searches` / `downloads` (`∞` = no limit) | Prowlarr history, last 24 h; limits per indexer in `abr-bar/limits.toml` (none for MAM) |
| My requests `n/5 in 7 days`, red + "next free" when used up | importer `/my-quota`: the viewer's own count from the quota ledger, nobody else's |
| MAM unsatisfied `n/limit`, red `n at risk` | qBittorrent (read-only Web API, all torrents, MAM = tracker host `*.myanonamouse.net`): seeding time < 72 h and added within 30 days; class + limit in `abr-bar/limits.toml` `[mam]` (MAM rules.php "Unsatisfied torrents": User 50, Power User 100, VIP 150, above 200). No MAM call |
| Next renewal / due subscription | due dates entries (`../Due-Dates`) with `show = ["books"]` (the VPN subscription, MAM VIP), read from `/var/lib/due-dates/due-dates.json`; a `[[subscriptions]]` entry in `abr-bar/limits.toml` is added to them |
| Library, Downloads: used/total, % (`df` numbers) | statvfs of `/mnt/seagate-black/library/audiobooks` and the qBittorrent + SABnzbd download folders; one chip per filesystem (same disk → "Library + Downloads") |

Renewal colours: yellow ≤ 30 days, orange ≤ 7, red on the end date. MAM colours: green < 70 % of the limit, yellow 70–90 %, red ≥ 90 % or any risk.

MAM rule (rules.php 2.5): every download seeds 72 h **in total within 30 days**. Approximation: qBittorrent's `seeding_time` is cumulative since the add (survives restarts), so "< 72 h and added < 30 days ago" = unsatisfied. Risks (red, names under **more**): `paused` (stopped/errored before 72 h), `removed` (gone from qBittorrent before 72 h; remembered in `/var/lib/abr-bar/mam-seen.json`, 0600, until 30 days after the add), `missed` (30 days over, still < 72 h). Next free = the seeding torrent closest to 72 h. qBittorrent down: chip "unavailable", rest unchanged.

VIP end date: `date` of the `mam-vip` entry on the [due dates page](https://due-dates.holy-grail.ch/) (MAM profile date), picked up within 10 minutes. When the class changes, update `class` + `unsatisfied_limit` in `abr-bar/limits.toml`.

Disk colours: green < 70 %, yellow 70–80 %, red ≥ 80 %, each meter marks 70 % (thin light tick) and 80 % (white tick) (both 1.8 TB HDDs; fastpi's disk alert fires at 85 %, so the bar warns first). Nothing is deleted automatically: torrents seed forever (MAM), the hint says so. Hints and disk names EN/DE (browser language).

| Part | Where |
|---|---|
| collector | `/usr/local/bin/abr-bar-usage` (Rust, `abr-bar-usage/`; `docker build --build-context abr-bar=abr-bar --target bin --output type=local,dest=abr-bar-usage/bin abr-bar-usage && sudo install -m 0755 abr-bar-usage/bin/abr-bar-usage /usr/local/bin/`, cargo test gates the build), `systemd/abr-bar-usage.{service,timer}` (every minute, user pi, Prowlarr key + `mouse/secrets/qbit_pass` via `LoadCredential`, network only to the gate 10.24.32.2:9697 and qBittorrent 10.24.25.2:8080) → `/var/lib/abr-bar/usage.json` (names and counts only) |
| served | books-proxy `/_hg/bar/usage.json` (mount `/var/lib/abr-bar`, ro), `/_hg/bar/my-quota.json` (→ importer, user from `X-authentik-username`), `/_hg/bar/bar.{js,css}`; config = `data-ib-*` on the injected `<script>` tag |
| shared code | `books-proxy/www/bar/bar-early.js`, `bar.{js,css}`, `bar/tip.js` and `abr-bar/indexer-bar-schema.md` are a vendored, unchanged copy of Seerr's `indexer-bar/www/bar-early.js`, `bar.{js,css}`, `tip.js` + `indexer-bar/schema.md` (HomeLab-BeefyServer, canonical). Never edit them here: change them on beefy (both test suites green), commit, then `scripts/sync-bar.sh` here. `--check` compares the sha256 with beefy's HEAD (beefy asleep = skipped, never woken); post-update check `books.bar-shared`. ABR wording (disk names, hints, note) lives in `abr-bar-usage/` |
| hints | `tip.js` (Seerr README "Hint boxes"), injected before `bar.js`: instant on hover (only a moving mouse, nothing pops under a resting cursor) / focus, first tap on phones; disk chip **name — sub**, used, free, free until the limit (red %, or "limit reached"), the rule one sentence per row; quota chip **My requests** + rule; MAM chip headline + rule rows. No browser `title`; without `tip.js` the bar works without hints |
| MAM chip | `books-proxy/www/mam.js` (ABR only, injected after `bar.js`): reads `usage.json` `mam` and adds the chip, the **more** section and the bar dot colour after each bar render; `bar.js` ignores the field. `mam` = {`ok`, `unsatisfied`, `limit`, `class`, `level`, `freesAt`, `risks[]` {`name`, `reason`, `seededHours`}, texts `label`/`hint`/`head`/`rule`/`risksHead`/`reasons` EN/DE} |

Install: `sudo install -m 0644 systemd/abr-bar-usage.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now abr-bar-usage.timer`, then `docker compose up -d books-proxy` (the mount needs `/var/lib/abr-bar`).

## Library naming (`importer/rust/src/naming.rs`)

`EN|DE|Other / First author / [Series without "Series"] / NN - Title`, from the Audible product (title, first author, series + position, language), fallback ABR webhook + MAM language flag. Files keep their download names (library convention, owner 2026-10-26); parts in subfolders are flattened as `CD1 - 01.mp3` because the merger works per folder. An existing folder is never overwritten (`exists` in the job list). Several audio files (MP3 or M4B parts) = `merge-wait` until M4b-Auto-Merge leaves one `.m4b`; only then the scan and match.

## Metadata (ABS)

After the copy (and the merge) the importer scans the language library, then `POST /api/items/<id>/match` (Audible of the request's region, by ASIN: details, cover, narrators, series, genres) and matches every author (description + picture; when the first Audible author ASIN has no picture it tries the other ASINs of the same name). Once per job (`matched` in `data/jobs.json`).

ABR's Audiobookshelf URL is `http://audiobook-importer:8000/abs`, which passes only GETs with ABR's read-only key and asks **every** language library (ABR itself knows one). ABR's own "already in library" check is off; the badge comes from the library check above. ABR's scan-after-grab POST ends there (404), the importer scans. ABS unreachable or slow → 502. Checked: this key gets 403 on item PATCH, item match and library scan.

Caveat: the match uses the requested Audible edition; the MAM upload can be another edition (other narrator/year).

### After the match ([spec](../../docs/specs/audiobook-metadata.md))

| Step | Rule |
|---|---|
| first match | ABS's Audible match with overrides (above), then every field's fingerprint → `data/metadata.json` (title, subtitle, authors, narrators, series, year, publisher, language, genres, tags, description, ISBN, ASIN, cover = path + size + time; file lock, an unreadable file stops the pass instead of starting empty) |
| release narrator | at search time the pass-through knows which releases are the requested narrator's (narrator search); the grabbed one is kept per info hash in `data/narrators.json`. Another narrator's release: match without the edition's cover (`overrideCover` false), the file's narrator put back afterwards |
| later match | an item with a fingerprint is never matched with overrides again: `PATCH /api/items/<id>/media` with only fields still as we left them or empty; a field changed by hand is kept, never the cover, never the narrator of another narrator's release; only the written fields are re-fingerprinted |
| author photo | Audible first (above); none → Wikidata portrait (P18), then the Wikipedia article's image, then the Open Library photo; any licence (private use, no credit line; the Commons licence is only recorded). Only a confirmed person, for every source: the author's name is a Wikidata (or Open Library) **label** of that person (an alias = pen name does not count) + one of our books as their work (P800/P50) or the birth year after "born" in the description; two confirmed people = none. Never replaces an existing photo. Source, licence and artist in `data/metadata.json` |
| series cover | line = publisher most volumes come from, this one included (tie: the lowest number); a volume from another publisher gets the same book's Audible edition of that line (same format, abridged or not; our narrator's edition first; images only from `m.media-amazon.com`), else a cover clearly more similar (colour layout + shape, margin 0.05) than its own; only when its cover is the one we recorded (not changed by hand, not an old unrecorded book); written as `series-cover.jpg` (temp file + rename, own `cover.jpg` stays), item rescan, `PATCH /api/items/<id>/cover`; a run that stopped half way is repeated |

All of it runs in the background after each import (never holds up the poll or `/owned`). Outside sources: one User-Agent (`HomelabAudiobookImporter/…`, no personal data), 1 request/s per host (Audible 3/s), 429/503 waited out (Retry-After, twice), JSON cached 30 days (Audible search 7) in `data/web-cache/`; a failed or busy source stops the lookup (a lower source is never used instead), the next pass asks again.

By hand (dry run unless `--apply`; the dry run checks what `--apply` would refuse; report on stdout):

| Command (fastpi, `~/Projects/Docker/Audiobook-Requests`) | Does |
|---|---|
| `docker exec audiobook-importer /audiobook-importer --author-photos [--apply]` | every author without a picture: source, confirming fact, licence if known |
| `bash scripts/metadata-catchup.sh [--apply] [report.md]` | books without ASIN: certain = same title + author, language, format, our narrator (if known), length ±1 % (narrator unknown ±0.5 %, ≥ ±3 min), one recording (same narrator > 2 min apart = two) → `PATCH` of the empty fields from that edition, read back (ABS must show that ASIN, else "not applied", nothing recorded); the rest listed; note in the 19:00 Telegram digest |
| `docker exec audiobook-importer /audiobook-importer --series-covers [--apply]` | every series volume off its line, with the chosen cover and what apply would do |

ABS permissions: field writes, the item rescan and `PATCH …/cover` need **update**, author photos (`POST /api/authors/<id>/image`) **upload**; the importer's user has exactly those two (`abs.user-importer`: update True, upload True, download and delete False). Set or repair: `python3 Docker/Audiobook-Requests/scripts/abs-importer-user.py` (idempotent, ABS API with the importer's key).

## Setup (config as code)

| Step | Command |
|---|---|
| Authentik apps | `Docker/Authentik/scripts/provision-books-sso.py` (README there) → `secrets/abr_oidc_client.json` |
| Prowlarr | `sudo python3 Docker/mouse/scripts/prowlarr-setup.py` |
| ABR settings | `sudo python3 scripts/abr-setup.py` (Prowlarr via policy pass-through, flags, auto-download, webhook, ABS, OIDC) |
| Login check | `bash scripts/verify-login.sh` (canary real login + MFA, ABR OIDC, Seerr link, search; canary disabled afterwards); `PUBLIC=1` = through the Cloudflare tunnel; `QUOTA_ASINS="6 ASINs"` also checks the limit (switch auto-download off first, delete the canary's requests after) |
| Requests bar | `systemd/abr-bar-usage.timer`, see "Requests bar" |
| Tests | importer: see "Rust importer" (unit tests include `fields.rs`, `authors.rs`, `catchup.rs`, `covers.rs`, `web.rs`); `python3 -m unittest discover -s Docker/Audiobook-Requests/scripts`; bar, MAM chip, sizes, library, library check (`owned.js`, `njs/gate.js`), all requests, links, icons: `cd books-proxy/tests && npm ci && npm test`, live icons `bash books-proxy/tests/icons-live.sh`; sync: `bash scripts/test_sync_bar.sh` |

## Rust importer

`importer/rust/` (axum + tokio + reqwest/rustls, `unsafe` forbidden, every outbound call with a timeout), one static musl binary in a `scratch` image, uid 65056, no shell. Replaced the stdlib-Python `importer/*.py` (2026-11-09), kept there as the reference until removed. Same env, same `data/jobs.json` and `data/quota.json`, same answers (checked below): naive ABR timestamps are local time in the container's `TZ` (ABR writes `datetime.now()` under Europe/Zurich, DST included), log lines in local time. Deltas to the Python: a job without ASIN imports from the webhook names, a non-object webhook body is a 400, only a `content_path` inside `DOWNLOADS` (`/downloads`) is copied and symlinks in a download are skipped (a failed job says "outside"), `/prowlarr/*` answers 502 when Prowlarr is down. `--probe http://<ipv4>:<port>/<path>` prints the status code from inside the image (mouse checks `qbit-bypass-scope`, `traefik-guard`).

| | Command |
|---|---|
| build | `flock ~/.cache/claude-work/rust-build.lock docker compose build importer` (one Rust build at a time on fastpi, `CARGO_BUILD_JOBS=2` from the compose args; dependencies and target are BuildKit cache mounts, a rebuild after a source change takes about 1.5 min) |
| unit tests | `flock ~/.cache/claude-work/rust-build.lock docker build --target test importer/rust` |
| black-box suite | `bash importer/tests/blackbox/run-image.sh` (the image's binary on the host against fakes for qBittorrent, ABS, ABR, Prowlarr, Audible: HTTP answers, files copied, downloads untouched, wedge fallback, quota ledger); `bash importer/tests/blackbox/run.sh` runs it against the old Python (Python bugs and Rust-only features skipped) |
| side by side | `bash importer/tests/sidebyside.sh [image]`: the image next to the live importer on a scratch copy of `data/`, same answers for `/library`, `/sizes`, `/all-requests`, `/my-quota`, the gates |
| deploy | `SERVICES=importer CHECK='curl -sf http://10.24.25.5:8000/health' Docker/_global/scripts/update-project.sh Docker/Audiobook-Requests recreate` (post-update check, automatic rollback) |
| rollback | restore `docker-compose.yaml` from `~/backups/rust-rewrite-2026-11-09/audiobook-importer/` (the Python service on `python:3.13-alpine`, also tagged `audiobook-importer:pre-rust-2026-11-09`), then `docker compose up -d importer` |
| weekly rebuild | `Docker/_global/rebuild-local.conf` (Mon): `build --pull --no-cache`, black-box suite against the new image, recreate with rollback |

## Secrets (`secrets/`, 0400)

| File | Owner | What |
|---|---|---|
| `abr_root_password` | 65055 | ABR root `abr-root` (backup login) |
| `abr_api_key` | pi | ABR API key for `abr-setup.py` |
| `abr_api_key_importer` | 65056 | ABR API key: the importer reads requests (language, abridged) |
| `abr_oidc_client.json` | pi | Authentik client id + secret |
| `qbit_pass` | 65056 | copy of `mouse/secrets/qbit_pass` |
| `abs_api_key` | 65056 | ABS API key `audiobook-importer` (empty = no scan/match) |
| `abs_api_key_abr` | 65055 | ABS API key of the read-only ABS user `abr` (only library + tag access; no download/update/delete/upload, cannot log in) |

ABS API key (by hand): Audiobookshelf → Settings → API Keys → Add API Key, name `audiobook-importer`, a user with **Can Update** (match is a POST) or root, no expiry → `sudo install -o 65056 -g 65056 -m 0400 /dev/stdin secrets/abs_api_key` (paste, Enter, Ctrl-D). Read on every use, no restart. ABS has one library per language folder (`/audiobooks/EN`, `/DE`, `/Other`): the importer scans the one holding the book.

## Recovery

| Problem | Do |
|---|---|
| OIDC broken | `.env` `ABR_FORCE_LOGIN_TYPE=forms`, `docker compose up -d abr`, log in as `abr-root` (`secrets/abr_root_password`); or `/login?backup=1` |
| Import stuck | `data/jobs.json` (state `pending` / `merge-wait` / `done` / `exists` / `failed`), `docker logs audiobook-importer` |

## MAM rules

Searches only on a request (no RSS), session `mam_prowlarr_id` only in Prowlarr, wedges on non-free grabs (never gift / sendWedge / Vault / bonus buys), whole torrents only. Seeding: copies keep the torrent seeding forever; qBittorrent has no global and no `abr` share limit (`prowlarr-setup.py --check` asserts it), nothing is ever stopped or removed for ratio. Prowlarr's hourly `/jsonLoad.php` (VIP check) is owner-approved (2026-10-26).
