---
groups: [streaming-requesters]
---
# Requesting films & series

**Address:** `https://requests.holy-grail.ch`

## Who can request
Accounts with the **requester** right (Jellyfin, Moonfin: any account, see [Popular](#from-jellyfin-popular-movies-and-shows)). No **Request** button or "no permission"? Ask the admin.

## Baby steps
1. Open `https://requests.holy-grail.ch`.
2. Press **Holy Grail** to sign in (first time: your account is created).
3. Type the title in the search box. Press Enter.
4. Press the right film or series.
5. Press **Request**. A box opens.
6. Leave **Can wait, download tonight** ticked, or untick it to download now.
7. Press the confirm button in the box. It is approved automatically.
8. Follow it under **Requests** in the menu.

## How long
| You picked | Ready |
|---|---|
| **Can wait** ticked (default) | downloads from 22:00, ready in the morning |
| **Can wait** unticked, or **⚡ Download now** | starts at once. Ready when the download ends |
| Rare film | can take longer, or may not be found |

Not there yet? [My request isn't there yet](request-help.md).

Looking for an audiobook? Use the **Audiobooks** entry in the menu (after Series), see [Requesting audiobooks](audiobook-requests.md).

!!! info "The media server sleeps"
    Requests runs on the media server. If it is asleep you see a **"Requests is starting"** page: wait about a minute and it opens by itself (reload if it doesn't). More: [Why you sometimes wait](waiting.md).

## Requesting

### Search tips
The search box understands four prefixes. Only one per search.

| Type this | Finds |
|---|---|
| `imdb:tt0111161` | the film or series with that IMDb number |
| `tmdb:278` | the TMDB number |
| `tvdb:81189` | a series by its TheTVDB number |
| `matrix year:1999` | a title, narrowed to one year (good for remakes) |

!!! tip "Where do I find the IMDb number?"
    It's in the IMDb address: `imdb.com/title/`**`tt0111161`**`/`. Type it with the prefix: `imdb:tt0111161`.

### Browsing with filters
**Discover → Movies** (or **Series**) → filter icon (top right):

- **Release date** from/to
- **Genres**, **Keywords** (and keywords to exclude)
- **Original language**
- **Streaming services** available in Switzerland (Netflix, Disney+, …)
- **Runtime**, **TMDB user score** + **minimum votes**, **age rating**, **status** (series)

!!! example "Example"
    German-language comedies since 2015, score at least 7, on Netflix CH: Original language *German* · Genres *Comedy* · Release date from *2015* · TMDB user score *7–10*, minimum votes *200* · Streaming services *Netflix*.

### From Jellyfin: Popular movies and shows
In Jellyfin, **Popular movies** / **Popular shows** (top bar or side menu) list what is popular in Switzerland and is available. **🌙 Download tonight** / **⚡ Download now** on a card makes the same request as here, without signing in to Requests (any Jellyfin account, 10 per 7 days; Jellyfin admins have no own limit, only the 30 per day for everyone). Pressing a poster opens its details with the same 🌙 / ⚡ buttons. See [Jellyfin home screen](jellyfin-home.md#popular-movies-and-shows). On the TV: pick 🌙 tonight or ⬇ now as the version and let the 10-second clip run to the end; Back cancels. The same limits apply as on the web.

### Advanced options
In the request dialog, **Advanced** is only needed in special cases. Leave the quality profile on the default (**4K preferred · older versions allowed**).

| You want | Choose |
|---|---|
| a must-have audio language | Tags: `audio-<language>`. A hard filter: nothing is downloaded without that audio |
| Swiss German (Mundart) | Tags: `audio-swiss-german`. Only Swiss German, any quality; if none exists nothing is downloaded |
| extra subtitles | Tags: `subs-<language>`, on top of English, German and the original language |

Old and rare titles are moved to a more tolerant quality profile automatically.

## When it downloads

### When will it download?
The search always runs at once. Only the download waits for the night: **22:00-06:00, and all Sunday** (cheaper power).

| You pick | Download starts |
|---|---|
| Requests: **Can wait** ticked (default) | tonight |
| Requests: **Can wait** unticked | at once |
| Jellyfin **Popular**: 🌙 Download tonight / ⚡ Download now | tonight / at once |
| Moonfin: **🌙 Tonight** / **⚡ Now** | tonight / at once |
| **⚡ Download now** on a title you requested, later | at once (searches first if nothing was found yet) |
| A new episode of a series you requested, on its release day | searched every 2 hours from 07:00 to 23:00, downloads at once when found, also with **Can wait** |
| Older episodes and upgrades | always at night, also after ⚡ |
| Nothing found yet (🧭) | searched again every night at 04:17, downloads at night when found |

"Tonight" usually starts at 22:05, when the server is woken for waiting downloads; otherwise around 4 in the morning, when it wakes for its night jobs. A download still running at 06:00 pauses (unless it finishes within 15 minutes) and continues the next night.

**At night:** films download in parallel, series one after another, episodes in order.

### Can wait: download tonight
The request dialog has a checkbox, **ticked by default**: **Can wait, download tonight (cheaper power)**.

| Box | What happens |
|---|---|
| Ticked | the title is searched at once, the download starts at night (22:00-06:00, all Sunday) when power is cheaper |
| Unticked | downloads at once (first download only; later episodes and upgrades wait for the night again) |

Untick it only when you want to watch it soon.

A title waiting for the night shows **Waiting for the night 🌙** instead of a stuck 0 %. That is normal.

### Status icons
Every requested title that is not in Jellyfin yet shows an icon next to the status and on the poster (hover, or tap on the phone, shows what it means):

| Icon | Means |
|---|---|
| ⏳ | waiting for an admin to approve the request; or **Nobody is sharing this file right now**: it starts as soon as someone does |
| magnifier (still) | just requested, the search starts in a moment |
| magnifier (pulsing) | searching right now (a few minutes), or waiting for other searches |
| 🌙 | Can wait: downloads at night (cheaper power) |
| 🧭 | searched, nothing found yet; tonight's search (04:17) keeps looking |
| 📅 | not released yet (with the expected date) |
| spinning ring | downloading now, with the percent; "Importing…" right after |
| ✅ | available in Jellyfin (or downloaded: Requests catches up within a few minutes after the import, "Downloaded — in Jellyfin shortly") |
| ◐ (half-filled circle) | partly available: released episodes still missing (the rest can show 🌙 🧭 📅, the magnifier or the spinning ring next to it); the status reads **Partially Available** in blue |
| ✅📅 | series complete so far: everything released is there, the next episode or season is not out yet (status **Available so far**) |
| ⚠️ | a download or import problem; hover or tap for the reason, e.g. **Wrong film downloaded (release from 2002, film is 1999), being replaced** or **Needs a manual import**. It also shows next to the spinning ring. An admin has a look (Requests / Activity) |

### Status on every poster
Every requested or downloaded title shows its status in a band at the bottom of the poster, on every device, without hovering:

| Band | Means |
|---|---|
| ✓ In library | in Jellyfin, ready to watch |
| ◐ 3 of 10 | series: that many episodes are in Jellyfin |
| 📅 Out 1 Feb | not released yet (with the year if not this year) |
| 🌙 Tonight | downloads tonight |
| ⬇ On its way | downloading now |
| ⏳ Waiting for OK | waiting for an admin |
| 🔍 Searching… | being searched |

- Titles that are neither requested nor in Jellyfin have no band. Requests by others show for everyone.
- Pointing at a poster (computer) shows the status instead of **Request**; for a title in Jellyfin a green **▶ Play on Jellyfin**.
- On a title page the status sits next to **Watch Trailer**, e.g. **📅 Waiting for release · requested 15 Nov**; hover or tap it for who requested it and when.
- **▶ Play on Jellyfin** opens the Jellyfin website on a computer and the Moonfin app on a phone or tablet.

### Download now
Open a title **you requested** → **⚡ Download now** (next to the request button). It starts the waiting download at once, at the higher daytime power price. Titles other people requested have no button; admins see it on every title.

No button but a note instead:

| Note | Means |
|---|---|
| **🌙 Low tariff — downloads now at the cheaper night price** | it is 22:00-06:00 or Sunday: everything waiting downloads now by itself |
| **⏳ Nobody is sharing this file right now** | the only download is a torrent nobody shares; it starts as soon as someone does. A press can't help |

Nothing grabbed yet: it searches first. **🔍 Searching…** shows while the search runs (several searches run one after the other). Found → **✅ Downloading**. Nothing found → **🧭 No release found yet**: the title goes back to the night queue (🌙) and tonight's search keeps looking; **⚡ Search again** tries once more.

### What happens after a request
Your request is searched for, downloaded (tonight, if **Can wait** is ticked) and added to Jellyfin, with audio and subtitles as described in [Audio & subtitles](../audio-subtitles.md). Rare films can take longer to find, or may not be found at all.

## Your requests

### My request: see and change it
Open a title **you requested** → the card **My request** under the title (tap to open).

| You can | How |
|---|---|
| change the quality | pick another in **Quality**; it then stays when you change languages later (**Quality kept (your pick)**) |
| add or remove audio / subtitle languages | × on a language, or **Add…**; removing one undoes it (no Swiss German any more → normal quality again) |
| switch Can wait on or off | the checkbox (off = downloads at once, like ⚡ Download now) |
| delete your request | **Delete request**; the question says exactly what goes. Already downloaded: **Remove request only, keep the files** is the default; **Delete files too** needs a second tap |

Press **Save**; within 2 minutes the server applies it and searches again if quality or audio changed (subtitles only: no new download). If someone else requested the same title too, the card is read-only: ask the admin to change it. Deleting then removes only your request; the title stays.

### Finished or not
Requests page → filter (funnel icon) → **✅ Request fulfilled** (fully in Jellyfin) or **⏳ Request not yet finished** (still searching, downloading or partly there).

### How long it stays
Titles leave the server 3 months after the last play, unless they are kept forever. The pill under **Status** shows the date. Keep forever and **🗑 Delete early**: [How long titles stay](retention.md).

### Who requested what
Everyone in the household sees all requests on the **Requests** page, with who asked for it. Requests from Jellyfin (🌙/⚡ on Popular, Moonfin, the TV placeholders) are made under your own Seerr account and marked **via Jellyfin**, **via Moonfin** or **via TV**. Without a Seerr account they appear under "Jellyfin popular" with your name in the marker.

### Sizes
Every request shows **Size** under Profile (German: **Grösse**).

| You see | Means |
|---|---|
| `45.3 GB` | on the server |
| `22.9 GB · 5 of 6 episodes` | series: some episodes still missing |
| `≈ 5.4 GB · in queue` | downloading or waiting for the night |
| `≈ 5.4 GB · problem` | downloading, but something is wrong (see ⚠️) |
| `—` | nothing downloaded yet |

A title's page shows **Size** too, in the facts box under Status: films with their quality (`45.3 GB · 2160p HDR10`), series with episodes (`143.7 GB · 16 of 16 episodes`; hover or tap for each season).

Sort by size: the **GB** box right of the sort → **Largest** or **Smallest** (all requests on one page). **Off** or picking Seerr's own sort brings the normal order back.

## Manual interaction
Sometimes a download needs a hand. Menu → **Manual interaction** (German: **Manuell beheben**); the amber number counts open problems. Everyone with request access can help, also on other people's requests.

Tabs: **Open** (needs a hand) and **Done** (what was fixed, and by whom).

| Problem | What to do |
|---|---|
| Downloaded, but can't be sorted in | **Check files to finish importing** → pick the film or episode for each file → **Import** |
| Downloaded, but the library already has it as good or better ("not an upgrade") | **Delete download** (German: **Download löschen**, second tap to confirm): removes the download, keeps the file in the library, no new search. Some files new, some not: import the new ones first, then delete |
| Wrong film, fake, or the download failed | **Wrong release — block it and search again** (second tap to confirm) |
| Nothing found for 3 days or more | **Allow older versions** (good for titles 12+ years old), or **Show releases** → **Download** on an allowed one |
| Removed from Radarr/Sonarr | **Add again** |
| Seerr could not hand it over | search the title in the box → **Use this one** |

In **Show releases**:

- Each release shows quality, size, languages and seeders; **Details ↗** opens its page at the indexer.
- **Read description** reads the release's description for languages (e.g. Swiss German) when its name doesn't say. Takes up to 3 minutes.
- Releases that are not allowed are folded under **N more, not allowed — show why**. After **7 days** with nothing found they get **Download anyway**: it downloads that one, and every night the server looks for a better version that replaces it.
- A file is imported only after its virus scan.

In **Done**, a title whose file came from a known release has **Pick another release** (the current file stays until the new one is in) and **Block this release** (by default keeps the current file until a replacement arrives). Downloads the server blocked by itself (wrong language, broken file) are listed here too.

## Own collections
Make a Jellyfin collection from a search, e.g. all films produced by Adam Sandler. Menu → **Collections** (German: **Sammlungen**).

1. Type a **name** and a **search**, pick the order (newest, most popular, best rated) and how many titles (1–100).
2. Press **Preview**. A name that fits several people asks which one.
3. Press **Save**.

| Search term | Finds |
|---|---|
| `actor:` `director:` `producer:` `writer:` | a person's films and series, e.g. `actor:Keanu Reeves` |
| `studio:` | a production company (films only) |
| `franchise:` | a film series, e.g. `franchise:Mission Impossible` |
| `genre:` `year:` `type:` `keyword:` | filters: `year:1990-1999`, `type:movie` or `type:series` |

- Terms combine (all must fit), up to 6.
- A few minutes later the list is in Jellyfin under **Collections & Trending** (browser: **Collections**), for everyone. Titles we have play; missing ones can be downloaded like a Top 10 title (10 per person per 7 days).
- Every night new releases that fit join the list.
- 5 lists per person. **Edit** / **Delete** for whoever made it (deleting keeps the films).

## Which version gets downloaded

### Priority order
You don't need to choose anything: the server picks the best version automatically, in this order.

| Order | What counts | Example |
|---|---|---|
| 1 | **Hard language tag** (if you set one under *Advanced*) | `audio-swiss-german`: without Swiss German nothing is downloaded |
| 2 | **Resolution and source** | 4K before 1080p; 4K Blu-ray › 4K web |
| 3 | **HDR** | at the same resolution, HDR beats non-HDR whatever the languages; 4K without HDR still beats 1080p HDR |
| 4 | **Languages** | original + English + German › original + English › original + German › original only |
| 5 | Picture and sound | Atmos/DTS:X › lossless (TrueHD = DTS-HD MA = FLAC = PCM, all equal) › DD+ Atmos › DD+ › DD/DTS › AAC; known good groups; fixed re-releases (REPACK) |
| 6 | Small extras (only between otherwise equal versions) | bonus material included (+Extras, featurettes) › a full season pack › each extra dub; never beats rows 2–5, never replaces a file on its own; file size never counts |

### Also counted

| Rule | What it means for you |
|---|---|
| A **remux** (untouched disc copy, largest) is the last resort | good encodes look the same at a fraction of the size, so they win |
| Torrents need at least **5 seeders** (old & rare titles: 1) | rare old films can take longer, or may not be found |
| **Usenet** is preferred when everything else is equal | |
| **Old formats** (DVD MPEG-2, VC-1, XviD, WMV, interlaced) | the server makes its own **2160p upscale** at night (from 22:10) and adds it as a second version; TVs and phones play it directly |
| **Anime**: series at most 1080p, films up to 4K HDR, never a remux | anime is drawn in 1080p, so "4K" anime episodes are just enlarged; anime films get real 4K HDR when it exists. Otherwise the same rules as above |

### Upgrades and editions
A film you already have is replaced only when the new version looks or sounds better (never just bigger, never for an extra dub), until it is 4K HDR with the original language and English (for English films: with German; anime series: 1080p with original + English; anime films like other films); after that it stays. German-only dubs are never downloaded.

A download whose sound has no German, English or original-language track (e.g. only French and Italian for an English film) is blocked right after the download and searched again; the old file comes back if there was one. You see it in [Manual interaction](#manual-interaction) → **Done**.

If the server grabbed the wrong film (same title, different year), it notices and replaces it automatically. Fake downloads (a program instead of a video) are removed and searched again automatically.

!!! note "Languages come from the release name"
    The server mainly knows the languages written in a release's name (e.g. *German.DL* = German + original). For a release that only says *MULTi*, it also reads the release's info file (NFO) where the indexer offers it; without one, it counts as original only until it has been downloaded. *MULTi* releases that only contain dubs and no original track are blocked automatically.

**Special editions:** longer cuts (Extended, Encore, Director's Cut, Uncut, …) are preferred whenever the same quality and languages exist; films you already have are upgraded once, at night (cheaper power). Language and quality always win.

## The indexer bar at the top

### What the bar shows
A thin bar at the top of every Requests page shows how much of the search services (indexers) is used up. **more** opens the full list; click **Indexers** to make the bar smaller.

| You see | Means |
|---|---|
| `8/100 searches` | searches used / allowed in the current window |
| `0/5 downloads` | downloads used / allowed |
| green · amber · red | under 70 % · 70–95 % · 95 % or used up |
| `used up, resets 14:32` | that indexer pauses until then |
| `∞` (under **more**) | no limit, only the count of the last 24 hours |
| Subscriptions | days left until a paid service ends; yellow 30 days or less, orange 7 days or less, red on the end date; `lifetime` never ends. In **more** grouped by type (Indexers, Usenet, VPN), the one ending soonest first |
| `usage unavailable` | the numbers can't be read right now; requests still work |
| `SSD 2.9/14 TB 20 %` | the fast disks (both SSDs together) where new downloads land; green under 70 %, yellow 70–75 %, orange 75–80 %, red from 80 % |
| `HDD 0.5/27 TB 2 %` | the big archive disk; green under 80 %, yellow 80–85 %, orange 85–90 %, red from 90 % |

### Storage and limits

- **Storage:** point at SSD or HDD (or open **more**) for the free space and the rule. From 70 % the SSDs are tidied up at night: titles nobody watched or added for 30 days move to the HDD (down to 60 %). They stay in the library and still play, the first seconds may just take a little longer. From 90 % on the HDD no new downloads are imported.

- **Used up:** your request may wait until the indexer resets. The other indexers keep searching.
- **When it resets:** "last 24 h" indexers when their oldest counted search is 24 hours old; "per day" indexers at midnight.
- Searches made by hand on the indexer websites are not counted.

!!! note "Admin: limits and renewal dates"
    Limits live in `indexer-bar/limits.toml` in the Seerr project on the media server. Renewal dates live on the due dates page (due-dates.holy-grail.ch, admin only): after a renewal set the new date there; the bar picks it up within 20 minutes.
