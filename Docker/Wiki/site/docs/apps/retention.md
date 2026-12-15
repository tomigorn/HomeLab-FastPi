# How long titles stay

New films and series don't stay forever: the disks would fill up. You choose what stays: old, rare and top-rated titles are suggested.

## The rule
| Title | Stays |
|---|---|
| most titles | **3 months** after the download or the **last play by anyone**. Watching it starts the 3 months again |
| **♾️ Keep forever** | always. Suggested for titles released 12 or more years ago, rare (few votes, Swiss German), or top-rated (IMDb 8.0 or more, with 25 000 votes or more): you tick it or not |

- Before it goes, a title shows **Leaving soon** for **7 days**.
- Nothing is removed that someone is in the middle of (Continue Watching, Next Up) or played in the last 14 days.
- After 1 month every title moves from the fast disk to the big one. It still plays, the first seconds may take a little longer.
- The big disk over 85 % full: the oldest titles leave a bit earlier.
- A title that left can be downloaded again at any time. Your likes and ratings in the [Tracker](tracker.md) stay.

## In Jellyfin
Two lists show what is leaving and what has left:

| List | Shows |
|---|---|
| **Leaving soon** | titles leaving in the next 7 days. Watch them now, or play them to keep them 3 more months |
| **Left the server** | titles that were removed. Download one again like a Top 10 title: **⬇ Download movie now** or **🌙 Download movie tonight** |

Where: on the TV **Media** (Android TV: **My media**) → **Collections & Trending**; in the browser **Collections**. How to download from a list: [Trending on the TV](jellyfin.md#trending-on-the-tv).

<!-- only: streaming-requesters -->
## In Requests
Every title in the library shows **On the server** on its page, and the same pill on the **Requests** page:

| Pill | Means |
|---|---|
| `🗑 Leaves on 26 Jan 2027` | leaves that day (3 months after the last play, or after the download if nobody played it). Tap it for the details |
| `♾️ Kept forever` | never leaves |
| `⭐ Fan favourite` | someone marked it, so it never leaves |
| orange `Leaving soon · 19 Nov` | leaves within 7 days |

### Keep forever
| Where | How |
|---|---|
| when requesting | tick **♾️ Keep forever** (below **Can wait**). This is your own **⭐ fan favourite** mark |
| a title in the library | its page → **On the server** → **⭐ Fan favourite**, or in [My library](#my-library) |
| undo | **Remove my mark**. Only the person who set a mark can remove it |

- Anyone who may request can mark any title. Use it for titles worth keeping, not for everything.
- **5 marks per person per week.** Removing a mark does not give the slot back.
- **Suggested titles** (old, rare, top-rated) show **💡 Suggested to keep forever** and the reason. Ticking one does **not** use one of your 5 marks. Nobody ticks it: it leaves after 3 months like any title.
- Titles kept automatically before 15 December 2026 stay locked: nobody can remove that, and they cannot be deleted early.

## My library
In the Requests menu: **My library**. Every title on the server, with its state and the buttons for it.

| Part | What |
|---|---|
| Top | how many deletions and marks you have left this week, and the box **Waiting for your OK** with **✅ Approve** / **✖ Deny** |
| List | the title, film or series, size and the same pills as above, plus **In the recycle bin until 3 Dec**. Filter **Mine** shows what you requested or marked |
| Buttons | **⭐ Fan favourite**, **Remove my mark**, **🗑 Delete**, **↩ Restore**, as far as you may |
| Several at once | tick titles, **🗑 Delete selected**. One box lists what goes to the recycle bin now and what is asked first |

## Delete early
Watched it and don't need it anymore? Remove it before the 3 months end, so the space comes back sooner.

1. Open the title in Requests.
2. In the facts box, row **Delete early**, press **🗑 Delete early**. Series: pick **Whole series** or one **Season**.
3. Press **🗑 Delete**. The box shows how many deletions you have left this week.

| Rule | What |
|---|---|
| Recycle bin | the files stay **7 days** in the recycle bin. **↩ Restore** on the title page or in My library brings them back (you, someone who requested it, or the admin) |
| Limit | **10 per week** per person (a waiting request counts, a denied one does not) |
| Needs an OK | a title with a **⭐ fan favourite** mark from someone else → that person is asked (your own mark does not block you). Someone else is in the middle of it (played in the last 30 days, not finished) → that person is asked. They answer with **✅ Approve** / **✖ Deny** on the title page or in My library. No answer in 7 days = not deleted. The box before you delete says which case it is: *Goes to the recycle bin at once* or *Becomes a request first* |
| Told | if you delete someone else's request, they get a message with a link to restore it |
| Afterwards | the title stays in Requests and can be requested again. It shows in **Left the server** in Jellyfin |
<!-- /only -->
