# Activity: titles for admins, headroom line

Status: 🔨 live 2026-12-15 except item 8 (⏸️ the Ookla CLI install could not be looked up: the official page loads by script)

## Goal
Admins see what is playing (titles on Watching and Listening). Users keep the category labels. A line at the top of Watching shows how many more transcodes beefy can take and how much internet upload direct plays have left.

## Done-list
1. ✅ **Tests first (Rust):** the group header goes to a role. `X-authentik-groups` containing `homelab-admins` = admin. Anything else, or no header = user. Users get no title fields in the `/api/state` JSON at all (the fields are missing, not blanked). Admins get them. Verify: `cargo test`, plus a real `curl` against the container from Traefik's address with and without the header.
2. ✅ **Title formats (tests):**

   | Kind | Shown |
   |---|---|
   | Movie | `Name` |
   | Series / anime | `Series S01E03` (`Series` alone when numbers are missing) |
   | Music | `Artist – Album` |
   | Audiobook (Jellyfin) | `Album` |
   | Audiobook (ABS) | `displayTitle` |
   | Live TV / other | `Name` |

   Downloads get no titles.
3. ✅ **Never stored or logged:** titles are kept only in the current poll's in-memory state. They do not go into metrics, logs, or the series index. Verify: a test that `/metrics` and the log lines carry none of the fixture titles, and `docker logs activity` after a real play.
4. ✅ **Page (`www/index.html`):** for admins, the title is in bold before the category in Watching rows and Listening rows. Users see an unchanged page. Verify: `verifier` screenshots as admin and as a `homelab-users` canary, desktop and 390 px wide.
5. ✅ **Headroom line, top of the Watching card:** "room for ~N more like the heaviest one now · direct plays: ↑ X of Y Mbit/s".
   - Each running transcode of a kind with limit L uses 1/L of the GPU.
   - N = floor((1 − Σ 1/L) × lowest L among the running ones), and never below 0.
   - Limit per transcode: the lowest among its red marks. With no red mark: the 4K limit for a 4K picture, otherwise the subtitles (1080p) limit. Audio-only "24 or more" counts as 24, and N is then shown as "N+".
   - Nothing transcoding: N = the limit of the most frequent transcode kind in Prometheus over the last 30 days, audio-only left out (today: subtitles, 9).
   - Tests cover every case, including mixed kinds (HDR + subtitles → 2).
6. ✅ **Prometheus read:** the service asks Prometheus for that 30-day count at most once an hour, only while someone is viewing, through one new internal route that allows exactly one query path. If it fails, the subtitles limit is used and the line says nothing extra. Verify: the route test in a real Traefik (`tests/traefik/run.sh`) and `docker logs traefik` clean.
7. ✅ **X:** the bitrate of all remote streams (transcodes included, with the same bitrate rule as `watching_summary`). LAN streams don't count. Verify: a test, and the real page during a remote test play.
8. ⏸️ **Y measured:** Ookla's official `speedtest` CLI on fastpi, weekly at night, only while beefy is asleep (nobody can be watching then; it never wakes beefy). It is skipped and tried the next night otherwise. The result goes to a small file mounted read-only into the service, the same pattern as `/limits`. No result yet: "↑ X Mbit/s · upload not measured yet". Verify: one real run, the file's content, and the page showing Y.
9. ✅ **Docs:** Activity README (line 3 rule: titles for admins, live only; the Page table; a new "Headroom" section; the speedtest timer), and the roadmap. Smoke test green.
10. ✅ **Final check:** `verifier` with real test transcodes (`test-transcodes.py start` on beefy). Screenshots of Watching as admin (titles + headroom line) and as a user (no titles, headroom line), desktop and 390 px wide.

## Untouched
- Headline, Downloads card, Resources card, metric names and labels.
- SSO: no change to flows, stages, or bindings (the groups header is already passed on).
- Users' view apart from the headroom line.
- Polling rules: nothing is polled while nobody is viewing, and beefy is never woken.

## Verified 2026-12-15
- 105 Rust, 33 black-box, 40 page tests, routes in a real Traefik; post-update 20/20.
- Real canary plays (HDR + subtitles, audio only): admin API shows "1917" and "Bob Trevino Likes It"; user and no header no `title` field; titles not in `docker logs` or `/metrics`.
- Headroom live: "~2+" during the plays, "~9" (usual kind subtitles from Prometheus) without; X = 0 (canary plays are LAN; a remote play not tested).
- Verifier as a normal user (canary in homelab-users): rows without titles, headroom line first, 390 px fits; screenshots `~/.cache/claude-work/activity-titles/shots/user-{1280,390}.png`.
- Item 8 open: Ookla's official install page could not be read (script-loaded); the line says "upload not measured yet".

## Decisions
- 2026-12-04 (owner, all ⭐): titles only for `homelab-admins`, live only, never stored or logged. Titles on Watching and Listening, not on Downloads. Headroom line at the top of Watching, using the lowest limit among the running transcodes, or the most common kind's limit when none is running, plus "direct plays: ↑ X of Y Mbit/s" with Y measured.
- 2026-12-04 Q1 a: X = all remote streams, transcodes included.
- 2026-12-04 Q2 a: N by GPU share (Σ 1/L).
- 2026-12-04 Q3 a: most common kind from Prometheus over 30 days, audio-only left out.
- 2026-12-04 Q4 a: a transcode without a red mark counts with the 4K limit (4K picture) or the subtitles limit.
- 2026-12-04 Q5 a: Ookla `speedtest` CLI, weekly at night on fastpi, only while beefy is asleep.
