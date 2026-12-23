# Report a problem

**Address:** `https://report.holy-grail.ch`

A film or episode won't play, has broken picture or sound, or is the wrong one? Report it: the server fixes most problems by itself, no admin needed. Works on the phone too. Something else broken (the app, the TV, skipping)? [Report a bug](#report-a-bug).

## Baby steps
1. Open `https://report.holy-grail.ch`. On the phone, tap **Report a single movie/episode**.
2. Search the title, or pick it from the list below the search (**Films** | **Series**, sort A–Z, release year, recently added or **recently watched by you**).
3. Series: pick the season, then tap **one or more episodes** (or **Select all**) — several wrong episodes go into one report.
4. Pick **what is wrong**. Add a note if you like (needed for **Other**).
5. Send. The status page updates by itself.

!!! tip "From Jellyfin"
    In Jellyfin in the browser, film, series, season and episode pages have a **⚠ Report a problem** link next to the TMDB/IMDb links. It opens the report with the title already picked. The TV and phone apps don't have the link: open the address directly.

## What the server does

| You pick | What happens |
|---|---|
| Doesn't start / stops, picture glitches, sound glitches, wrong title or episode | the broken version is blocked and another one downloads at once |
| Bad video quality | a better version downloads, if there is one ("no better version found" otherwise) |
| No sound / wrong audio track, wrong language | if the file has German, English or the original language, the admin has a look (try switching the track first: [Audio & subtitles](../audio-subtitles.md)); otherwise a version with one of them downloads |
| Subtitles missing, wrong or out of sync | the subtitles are searched again; the film stays as it is |
| Other | the admin has a look |

- You keep the old version until the new one is in Jellyfin.
- Nothing found? The report stays open and the admin has a look.

## Limits
- **5 reports per day.** A report with several episodes counts as one.
- **1 open report per film or episode.** Someone was faster? You see their report's status instead; in a report with several episodes, those are skipped and the page says how many.

<!-- only: streaming-requesters -->
## Audiobooks

A book in Audiobookshelf has wrong or missing chapters, broken sound, is the wrong book or reader, or has wrong details or a wrong cover? Report it on the audiobook site: the admin has a look and answers you there.

1. Open `https://books.holy-grail.ch` → **Library**, find the book, tap **⚠ Report a problem** under it (or **Report a problem** in the top bar and pick the book).
2. Pick **what is wrong**. Add a note (needed for **Other**) and, for sound or chapter problems, **where** (e.g. *ch 3, 12:40*).
3. Send. It shows up under **Your reports** with its status and, later, the admin's reply.

- **5 reports per day**, **1 open report per book** (someone was faster: you see their report's status).
- You can **Edit** or **Delete** a report while it is **Open**.
- Only books you can open in Audiobookshelf can be reported. Nothing is replaced automatically: the admin fixes it by hand.
<!-- /only -->

## Report a bug

For problems that aren't one title: the app, the TV, skipping, login…

1. Open `https://report.holy-grail.ch`. Phone: tap **Report a bug**. Computer: **+ Report a bug** on the right.
2. Describe what's wrong. Add the device or app if you like (e.g. *Samsung TV, Moonfin*).
3. Send. It shows up under **Your bug reports**.

| Status | Means |
|---|---|
| Open | sent, nobody has looked yet; you can still **Edit** or **Delete** it |
| In progress | the admin is on it |
| Fixed | done; the reply says what changed or what to do |
| Won't fix | can't or won't be changed; the reply says why |

- **5 bug reports per day**, separate from the 5 film/episode reports. Deleting one doesn't give it back.
- Only you and the admins see your bug reports.
