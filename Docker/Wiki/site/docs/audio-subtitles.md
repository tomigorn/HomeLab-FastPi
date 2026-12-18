# Audio & subtitles

## Audio

### Which version do we get?
We always keep the **original language**, plus German and English audio when a release has them. Ranking, best first:

| Rank | Audio in the file |
|---|---|
| 1 | original + German + English |
| 2 | original + English |
| 3 | original + German |
| 4 | original only |

A release that only has a dub and no original track is never taken. The same applies to films, series and anime. Titles already in the library are upgraded when a better version exists, up to 4K HDR (see the full order below).

A download without German, English or original-language sound is blocked automatically and searched again.

Picture quality (resolution, HDR) is decided **before** languages; extra languages beyond original, English and German only add a small bonus between otherwise equal versions.
<!-- only: streaming-requesters -->
Full order: [Which version gets downloaded](apps/requests.md#which-version-gets-downloaded).
<!-- /only -->

**Subtitles:** English, German and the original language, each synced to the original voices.

### What plays by default?
Jellyfin starts with the **original language** (the track is labelled **(Original)**), unless you've set a preferred audio language in your profile and that language exists for the title. Tracks you pick yourself are remembered per film or episode.

!!! tip "Set your subtitle language once"
    Jellyfin web or phone app: profile → **Settings** → **Subtitles** → **Preferred subtitle language**. Without it, subtitles only appear for forced parts.

### Only the languages we use
Streaming downloads carry every language, sometimes 20–50 tracks. The server now keeps only these:

| | Kept |
|---|---|
| Audio | the original language, German, English, and a language requested for the title |
| Subtitles | English, German, the original language, and requested subtitle languages; their **Forced** and **SDH** tracks too |

- Tracks have plain names: *English*, *German (forced)*, *English (SDH)*, *Japanese (Original)*.
- No subtitle switches itself on; your settings decide (below).
- Every kept subtitle is checked: is it really the language in its name, and does it match the voices? Off by more than half a second → fixed.
- New downloads are tidied right after they arrive; older titles are tidied over the following nights.

Missing a language that used to be there? Ask the admin: removed tracks are kept 30 days and can be put back.

## Subtitles

### Subtitles automatically when the audio isn't your language
Set this once and Jellyfin turns on subtitles by itself whenever the film plays in another language:

1. Open Jellyfin in the browser → your **profile icon** (top right) → **Settings** → **Subtitles**.
2. **Preferred subtitle language:** your language, e.g. *English*.
3. **Subtitle mode:** **Smart**.
4. **Save**.

| The film plays in… | You get |
|---|---|
| another language (e.g. the Spanish original) | subtitles in your language |
| your language | no subtitles (only short foreign-language parts, if the file has them) |

!!! info
    This is saved in your profile, so it works on your TV and phone apps too. Jellyfin allows one subtitle language. Set **Playback → Preferred audio language** the same way if you want a dub in your language whenever one exists.

### Which subtitle track is which?
| Track name | Shows |
|---|---|
| **English**, **German**, … | everything spoken |
| … **Hearing Impaired** / SDH | everything spoken + sound cues ([music]) and speaker names |
| … **Forced** | only what is *not* spoken in that language (foreign dialogue, signs); exists only when the audio is in that language |
| … **(signs & songs)** | only signs and song lyrics (anime), no dialogue |

Want full subtitles? Never pick **Forced**. With subtitle mode **Smart** (above) Jellyfin picks the right one by itself.

### Translated subtitles
Missing German or English subtitles? If no human-made subtitle turns up within about two days, one is machine-translated at night from the best subtitle the title has (English or German first, then the original language). The translation runs on our own server, nothing is sent out.

| Track name | What it is |
|---|---|
| **German (translated)** / **English (translated)** | machine translation, same timing as its source; can sound clumsy |
| … **(translated) - Hearing Impaired** | translated from an SDH subtitle, so it has sound cues ([MUSIK]) too |

- A human subtitle always wins: as soon as one is found, it replaces the translation (the translated track disappears the next morning).
- Forced subtitles are never translated.

### Burnt-in subtitles and logos
Some downloads have subtitles or a channel logo burnt into the picture, so they can't be switched off. New downloads are checked: such a version is replaced by a clean one by itself, even if that is a lower resolution. A clean version is looked for a few times; if none exists, the old one stays.

## Switching audio or subtitles
| Where | Audio | Subtitles |
|---|---|---|
| Browser, Android and iPhone apps | film page: **Audio** dropdown under Play; while playing: **Audio** button in the bottom bar | while playing: subtitle button in the bottom bar |
| Android TV | playback overlay: **Select audio track** | playback overlay: subtitle button |

!!! note "Swiss German"
    A Swiss German track is often labelled "German" like High German. Pick it by its title (for example "Schweizerdeutsch").

!!! tip "Subtitles feel early or late?"
    Subtitles are timed to the **original voices**. If you watch a dub, switch the audio to the original.
