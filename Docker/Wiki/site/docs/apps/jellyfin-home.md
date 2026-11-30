# Jellyfin home screen

The rows on the Jellyfin start page. They are **the same for everyone** and can't be changed or hidden, except the Top Classics & gems and Top Intriguing rows ([hide them](#hide-rows)). A row with nothing to show yet stays visible with a short grey hint.

## Rows, top to bottom
The page comes in groups. The wide rows (Studios, Networks, genres) and the coloured **My List ♥** band sit between them.

| Group | Row | What it shows |
|---|---|---|
| Keep watching | **Continue Watching** | what you started and didn't finish |
| | **Next Up** | the next episode of series you are watching |
| | **Coming soon** | new episodes and films soon: **one card per series with its next episode** (e.g. S03E05 · Thu 5 Nov), soonest week first, the most anticipated first within a week. Already in Jellyfin (earlier episodes, the film): opens its page. Not yet: opens a details page (story, ratings, cast, trailer); it comes by itself |
| — | **My List ♥** | your favourites, as a coloured band |
| New | **Recently Added** (films, series) | the newest additions |
| | **Top Switzerland: Series** | the 20 most watched series in Switzerland right now: Netflix's weekly Top 10, then the most popular on the other services ([the tabs](#the-three-tabs)) |
| | **Top Classics & gems: Series** | the 20 best rated series that are 3+ years old |
| | **Top Intriguing: Series** | the 20 best rated series of the last 3 years (a new season counts). Not downloaded yet = dimmed with 🌙 / ⚡, in all three rows. Also in Moonfin |
| — | **Studios** | browse by film studio (big studios, others once they have 2+ films) |
| Your history | **Recently Watched Movies** | films you finished in the last 60 days |
| | **Recently Watched TV Series & Collections** | only **fully finished** series and **complete** film collections, last 60 days |
| | **Top Switzerland: Movies**, **Top Classics & gems: Movies**, **Top Intriguing: Movies** | the same three lists for films |
| — | **Networks** | browse by network (Netflix, HBO, …) |
| For you | **Because you watched …** | similar films and series you haven't seen; **a different title each time** you open the home, favourites more often |
| | **Hidden Gems** | well-rated (IMDb 7.5+), not watched yet |
| By region | **Nordic**, **Spanish-language**, **French**, **Swiss & German-language**, then e.g. **Anime**, **Japanese** | films and series by original language (Swiss: made in Switzerland); a region shows once it has 4+ titles, at most 6 rows; updated every night. Also in Moonfin |
| — | **Movie Genres** | browse film genres |
| Collections | **Finish These Collections** | collections you started, closest to done first |
| | **Collections** | film collections (e.g. all Harry Potter films) |
| — | **Series Genres** | browse series genres |

### Hide rows
Don't want **Top Classics & gems** or **Top Intriguing** (series or movies) on your home?

1. Your profile picture (top right) → **Settings** → **Home**.
2. Untick the row under **Suggestion rows on the home** (German: **Vorschlagsreihen auf der Startseite**). Saved at once.

Applies to your account on the website and in the Jellyfin apps. Tick it again to bring the row back. The lists stay on the **Popular** pages. **Top Switzerland** can't be hidden.
In **Moonfin** the rows are set in the app's own home row settings.

## Popular movies and shows
**Popular movies** and **Popular shows** (German: **Beliebte Filme** / **Beliebte Serien**) in the top bar, the side menu or, on the TV, the 🎬 / 📺 buttons next to search. Each opens a page with three tabs, films or series only. The TV apps show the lists under **Collections & Trending** (see [Trending on the TV](jellyfin.md#trending-on-the-tv)).

### The three tabs

| Tab | Shows |
|---|---|
| **Popular** (Beliebt) | what streams in Switzerland right now: **Top Switzerland** = Netflix's weekly Top 10 for Switzerland (new every Tuesday), then the most popular on the other services (TMDB, data by JustWatch) |
| **Classics & gems** (Klassiker & Geheimtipps) | IMDb 7.5 or more with at least 10,000 votes, released 3+ years ago; nothing that is also in Intriguing. Doesn't have to stream in Switzerland |
| **Intriguing** (Spannend) | IMDb 6.4 or more (films 10,000+ votes, series 5,000+), released in the last 3 years; a series counts by its latest episode |

Every tab has the same rows: **Top** (20, ranked), one row per service (Netflix, Prime Video, Disney+, Apple TV+, Sky, Play Suisse, Paramount+, blue TV; 20, ranked; Sky has no films row, and a service row with fewer than 8 titles is hidden), then genre rows (Horror, Documentary, Animation, Kids & Family, Thriller, Crime, Mystery, Sci-Fi & Fantasy, Action, Romance, Comedy, Drama) and region rows (Nordic, French, Spanish-language, Swiss & German, Anime, Japanese), 40 each, **mixed new every week**, without rank numbers. A title shows in one genre row and one region row only. Classics & gems and Intriguing are ordered by IMDb rating, weighted by the number of votes. The lists are renewed over the week, a few rows each night.

### The cards
Every rank is shown; the card says what you can do:

| Card | Means | Press |
|---|---|---|
| normal poster | it is in Jellyfin | the poster to watch it |
| dimmed poster, **1080p / 2160p available** | not here yet, but a good version exists | **🌙 Download tonight** (lower electricity cost) or **⚡ Download now** (at once, daytime electricity price) |
| dimmed, **🌙 / 🔍 / 📅 / ⬇️** | already requested: waiting for the night / searching / not released yet / downloading | nothing, it comes by itself |
| grey, with a red banner **Not able to download** (German: Nicht herunterladbar) | no good version found so far; checked again every night | nothing yet: the buttons appear by themselves once a release exists |
| dimmed, **not checked yet** (noch nicht geprüft) | nobody has looked for a version yet; the Top rows and the first titles of each row are checked first, the rest over the next days | nothing yet: the buttons appear once a release is found |

Press the **poster** of a title that isn't here yet: a details page opens (story, IMDb / Rotten Tomatoes / TMDB, cast, trailer) with the same buttons. Trailer: press ▶; if it can't play here, **Open on YouTube**. Back / Esc closes the details, the list stays open.

### Requesting from here

- Everyone with a Jellyfin account may request here, no Requests login needed. **10 requests per person per 7 days**; the buttons say when the limit is reached.
- A series: **🌙 / ⚡ asks which seasons** (on a computer or phone). Tick one or more; **each season counts as 1** of your 10. Seasons you have or already requested show their state instead of a box.
- Very long seasons (more than 30 episodes, e.g. anime): you pick **parts of 25 episodes** (Episodes 1–25, 26–50, …); **each part counts as 1**.
- A series you **already have** but with seasons missing: **＋ More seasons** (Weitere Staffeln) on its card. It lists only the seasons or parts not here and not requested yet; tick them, then **🌙** or **⚡**. Nothing missing, or the rest already on its way: no button.
- On the TV and in Moonfin there is no choice: the season shown on the card (e.g. **S4**) is requested.
- A film is one press, one request.
- Rows scroll sideways (on a phone swipe).
- On the TV the two buttons show only **🌙** and **⚡**; the line next to the row title says what they do.
<!-- only: streaming-requesters -->
- A title shows up in Jellyfin after its download. Details on requests: [Requesting films & series](requests.md).
<!-- /only -->
<!-- only: !streaming-requesters -->
- A title shows up in Jellyfin after its download. Not there yet? [My request isn't there yet](request-help.md).
<!-- /only -->

## On a title

### Play on TV
Tap the TV icon on a title page, a card, an episode row or in the player, then pick your TV from the list (open Moonfin on the TV first). In the player it is called **Continue on TV**: the TV carries on where you are and the browser stops. Series continue where you stopped.

Popular cards of titles you own show the same small TV icon as other cards (on hover, or tap the round icon on a phone). Coming soon cards have none: tap the card to open the show.

### Remove from Continue watching

#### Jellyfin website
1. Home (or Movies / Shows tab), row "Continue watching".
2. Computer: point at the title, click the crossed-out eye. Phone: tap the crossed-out eye top right on the picture.
3. The title disappears. Changed your mind? Tap "Undo" in the message at the bottom (5 seconds).

Only the resume point is cleared. Watched status, favourites, My List and Next Up stay as they are.

#### Moonfin (TV and phone app)
1. Home, row "Continue watching".
2. Hold OK (remote) or press and hold (phone) on the title.
3. Choose "Hide from Continue Watching".

Note: in Moonfin this also clears the play history of that title, and an episode hides the whole series from "Continue watching" until you watch it again. If you only want to drop it from the row, use the website.

### Add to My List
Open a film or series and press the **heart** button. It shows up under **My List ♥**. Press the heart again to remove it.

## Row not updating?
| Where | What to do |
|---|---|
| Browser | **Ctrl+Shift+R** (Mac: **Cmd+Shift+R**) |
| TV app | close the app fully and open it again |

!!! info "A finished series isn't in 'Recently Watched' yet?"
    It appears the next time you open the home screen, at the latest a minute later.
