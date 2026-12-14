# Help & FAQ

## Account and login

??? question "I lost my authenticator / phone"
    Ask the admin to reset your second factor. You'll set it up again at your next login.

??? question "I forgot my password"
    On the login page press **Forgot password?**. You need access to your email and your authenticator. The email link works for **10 minutes**: no email or link expired? Ask again.

??? question "A tile is missing on my dashboard"
    Jellyfin and the Tracker come with your invite. Requests and Request audiobooks are switched on by the admin: ask. Audiobooks, Profile picture and this guide are for everyone.

??? question "A page says \"Access blocked\""
    The protection in front of all Holy Grail pages blocked your internet connection because it looked like an attack or a bot. Usually a mistake or a shared network (hotel, office). Try again in a few hours or on mobile data; still blocked, send the admin the address shown on the page.

??? question "The login says \"Sign-in blocked\" while I travel"
    The login works from every country. It only blocks a sign-in that comes from too far away from your last one to be a real trip (for example Zurich in the morning, Tokyo an hour later). Then: connect the Holy Grail VPN and sign in again, or ask the admin to let you in for your trip (best before you leave). A sign-in from a country you never used before also sends the admin a message.

??? question "How do I log in to the Tracker?"
    Press the **Holy Grail** button on its login page. See [Tracker](apps/tracker.md).

## Watching

??? question "Jellyfin, Requests or the Tracker is slow to open"
    The media server sleeps when nobody uses it and takes about a minute to wake. Wait on the waiting page ("asleep, sign in to start" or "Requests is starting") and reload if it doesn't open by itself. Nothing after 2 minutes: see [Why you sometimes wait](apps/waiting.md).

??? question "The TV app asks for a password"
    There are no passwords in Jellyfin. Use **Quick Connect**, see [Watching](apps/jellyfin.md).

??? question "The Jellyfin app can't connect"
    Use the address `https://jellyfin.holy-grail.ch` (not `sso.holy-grail.ch`), sign in with **Quick Connect**, and give a sleeping server a minute. See [Watching](apps/jellyfin.md).

??? question "A film or episode won't play, or picture or sound is broken"
    Report it on `https://report.holy-grail.ch`: the server replaces the broken version by itself. See [Report a problem](apps/report.md).

??? question "The film plays in the wrong language"
    Switch the audio track while playing, see [Audio & subtitles](audio-subtitles.md).

??? question "A row on the Jellyfin home screen looks old"
    Reload with Ctrl+Shift+R, or close and reopen the TV app. See [Home screen](apps/jellyfin-home.md).

??? question "There is no Skip intro button"
    New episodes get their buttons the next day. For recaps and previews, turn on **Ask to skip** in Settings → Playback → Advanced. See [Skip buttons](apps/skip-buttons.md).

## Requests

<!-- only: streaming-requesters -->
??? question "A film I requested isn't there yet"
    Steps: [My request isn't there yet](apps/request-help.md). Rare films can take longer to find. Check the status under **Requests**. If **Can wait** was ticked in the request, the download starts at night. Need it sooner? Ask the admin, or untick the box next time. See [Requesting](apps/requests.md#can-wait-download-tonight).
<!-- /only -->
<!-- only: !streaming-requesters -->
??? question "A film I requested isn't there yet"
    Steps: [My request isn't there yet](apps/request-help.md). Rare films can take longer to find. **🌙 Download tonight** starts the download at night. Need it sooner? Ask the admin.
<!-- /only -->
<!-- only: streaming-requesters -->

??? question "Requests says 'Waiting for the night'"
    The download starts at night when power is cheaper. See [Requesting](apps/requests.md#can-wait-download-tonight).
<!-- /only -->

<!-- only: streaming-requesters -->
??? question "Why did a series arrive as one big download?"
    Complete season packs are preferred over single episodes: fewer, faster downloads. See [Requesting](apps/requests.md#which-version-gets-downloaded).
<!-- /only -->
<!-- only: !streaming-requesters -->
??? question "Why did a series arrive as one big download?"
    Complete season packs are preferred over single episodes: fewer, faster downloads.
<!-- /only -->

??? question "A download failed"
    Nothing to do. A failed download is noticed within seconds and another release is searched automatically. Downloaded files are virus-scanned: executables and archives are blocked at once, video files are scanned in the background.

<!-- only: streaming-requesters -->
## Audiobooks

??? question "Audiobook request: limit reached"
    You can request 5 audiobooks per 7 days. Try again when an earlier request is a week old. See [Requesting audiobooks](apps/audiobook-requests.md).

??? question "My audiobook isn't in Audiobookshelf yet"
    It appears after download and import, normally within minutes to hours, in the library of its language. If no release exists in that language, the request stays open. Check **All requests** at `books.holy-grail.ch`.

<!-- /only -->
## Anything else

??? question "Something else"
    Ask the admin.
