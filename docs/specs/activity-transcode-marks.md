# Activity: transcode reasons as marks, with limits

Status: ✅ done 2026-12-04 (page, limits file, measurement of all four parts, monthly timer, digest, verifier screenshots); mockup https://claude-mockups.holy-grail.ch/activity-transcode-marks/

## Goal
The Watching card shows per transcoding stream at a glance which part forces the transcode (4K, HDR, subtitles, audio) and how many streams of that kind beefy can take at once, measured, not guessed.

## Done-list
1. Limits measured on beefy (plan below), written into this spec and the Activity README as a table: type · streams at once · what ran out (GPU, CPU) · date, driver, Jellyfin version.
2. Tests first (Rust): Jellyfin reason names → the four marks (plain words), 4K/HDR from the stream's video (`video_range`, height ≥ 2000), the stream limit = the lowest limit among the red marks, direct plays get no marks; `/api` JSON carries marks + limit.
3. Watching rows (`www/index.html`): all four marks on every transcode, "–" (grey) where a part does not apply (mockup variant A); red = forces the transcode; hover and tap show the limit text; "limit N at once (part)" next to the marks. "container", "bitrate", "video codec", "other" reasons stay as plain text after the marks.
4. Headline and metrics unchanged (`activity_transcode_reasons` keeps its labels).
5. Checked by the `verifier`: screenshots of the Watching card with a real transcode (one HDR 4K + picture subtitles, one audio-only) at desktop and 390 px width, plus a tap screenshot of a mark on the phone width.
6. Monthly re-measure: a timer on beefy (night window slot or Sunday, `Server/9-Night-Schedule.md`), runs only when Jellyfin has no session and stops a step when one starts; writes the limits file the Activity page reads; result in the digest.
7. README (Activity) "Watching rows" line + the limits table; roadmap.

## Measured (2026-12-04, Jellyfin 12.4.0, iHD 26.3.5)

| Type | Streams at once | Ran out | Steps (slowest copy) |
|---|---|---|---|
| 4K HEVC SDR → 1080p | 5 | GPU 100 %, CPU 8 % | 1: 6.42× · 2: 3.12× · 3: 2.07× · 4: 1.55× · 5: ok · 6: 1.03× |
| 4K HDR → 1080p SDR tone-map | 4 | GPU 100 %, CPU 9–16 % | 1: 5.74× · 2: 2.72× · 3: 1.80× · 4: 1.37× · 5: 1.10× |
| 1080p H.264 PGS burn-in | 9 | GPU 100 %, CPU ≤ 10 % | 1: 12.61× · 2: 6.24× · 3: 4.09× … (one-off run 2026-12-04 05:52) |
| audio only, EAC3 → AAC | ≥ 24 (test maximum) | nothing | same run |

## Measuring the limits (beefy, daytime, nobody watching, outside 03:55-04:45)
- Per type, the ffmpeg command Jellyfin really runs (copied from the transcode log of one real play each): 4K HDR → 1080p SDR tone-map; 1080p H.264 with PGS burn-in; 4K HEVC SDR scaled to 1080p; audio-only (video copy, EAC3 → AAC).
- Run 1, 2, 3 … copies at once in a throw-away container of the Jellyfin image (`/dev/dri`, as the chapters test run), output to null, 3 min each.
- Limit = the highest count where every copy stays ≥ 1.2× realtime (fps ≥ 1.2 × source fps); record GPU busy (`intel_gpu_top -J`), CPU, RAM per step.
- Stop a step at once when a real session starts (Jellyfin `/Sessions` polled every 10 s); beefy keep-awake marker for the run, removed at the end.
- Estimate: about 1-2 h of beefy time, no disk writes besides the logs.

## Untouched
- Jellyfin's encoding settings, the other cards, the anonymity (counts only, no titles or names), the Prometheus metric names.

## Decisions
- 2026-12-03 (owner): marks per stream (4K, HDR, subtitles, audio), ❌ red = forces the transcode, plain words, hover = the limit for that type, next to the marks the lowest limit = the real bottleneck; limits measured on beefy, not guessed.
- 2026-12-03 (owner): limits measured again automatically every month, at night or on a Sunday, only when nobody streams.
- 2026-12-03 (owner, mockup): variant A, all four marks on every transcode, "–" where a part does not apply.
- 2026-12-04 (build): 4K = the quality label's 4K (height ≥ 2000 or width ≥ 3800, letterboxed films too); 4K red when Jellyfin converts the picture itself (Video*/RefFrames/ContainerBitrate reasons), not for HDR tone-mapping alone. Limits file = Prometheus text (`beefy_transcode_limit_*`), pulled by `beefy-idle-pull` like beefy's other figures. Timer first Sunday 04:48 (the 03:58–04:45 window is full). Measuring and test-play scripts in Python like the rest of beefy's Jellyfin tooling (no Rust toolchain on beefy). The commands are copied once per Jellyfin update (`capture`), not each month.

## Open questions
- none
