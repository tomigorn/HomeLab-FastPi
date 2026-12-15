# Activity

Who is watching (Jellyfin, beefy), who is listening (Audiobookshelf, fastpi), what is downloading or waiting. Categories and counts, no names. Titles only for `homelab-admins` (`X-authentik-groups`), live only: never stored, logged or in the metrics; users get no title field at all.

- **URL:** https://activity.holy-grail.ch (Holy Grail SSO, groups `homelab-admins` and `homelab-users`; LAN/VPN now, internet after [Owner steps](#owner-steps))
- **Polls only while someone looks:** nothing (no Waker, no gate, no ABS, no qBittorrent, no InfluxDB) while nobody has the page open; see [Polling](#polling).
- **Never wakes beefy, never keeps it awake:** beefy is asked only while Beefy-Waker `/status` (never wakes) says `up`; the requests go to the read-only `activity-gate` on beefy, whose port is excluded from beefy's idle watcher.
- Rust, scratch image, uid 65060, read-only, no capabilities, 32 MB, no host port. Connections from addresses in neither `PAGE_ALLOW` nor `METRICS_ALLOW` are closed right after accept (no slot taken), so a neighbour on traefik_proxy cannot starve Traefik or the healthcheck. The page's Content-Security-Policy is set by the service: the one inline script and style allowed by their SHA-256 hashes (computed from the embedded page at start, `rust/src/csp.rs`), no `'unsafe-inline'`; `img-src 'self' data:` for the favicons.
- **Favicon:** `www/icons/` (purple gradient circle with signal bars, like the books site's), embedded in the binary and served with the page: `/favicon.svg`, `/favicon.ico` (16/32/48), `/icons/favicon-16x16.png`, `/icons/favicon-32x32.png`, `/icons/apple-touch-icon.png` (180, square); same peers as the page, never a viewer, `max-age=86400`.

## Data flow

```
browser ─► Cloudflare/AdGuard ─► Traefik (authentik@file) ─► activity:8080  /  /api/state  (answers only Traefik 172.24.255.3)
Prometheus ─► activity_metrics (10.24.40.0/29) ─► activity:8080/metrics

activity, per poll:   traefik:8080/activity/waker/status ─► Waker 192.168.1.2:9001/status
                      Waker up? ─► GET traefik:8080/activity/gate/<contract paths> ─► gate 192.168.1.102:8095, side by side, one attempt each, 3 s timeout, Connection: close
                      Audiobookshelf audiobookshelf:8080 /api/sessions/open
                      traefik:8080/activity/qbit/api/v2/torrents/info?category=abr ─► qBittorrent 10.24.25.2:8080 (no login)
                      traefik:8080/activity/abr/counts ─► audiobook-importer 10.24.25.5:8000/counts (Traefik's address only)
                      InfluxDB influxdb:8086 (network activity_influx, read-only token) POST /api/v2/query: Telegraf's container figures
```

## Polling

| Situation | Polls |
|---|---|
| no `/api/state` within `VIEWER_SECONDS` (120) | none |
| first `/api/state` after that | one poll at once; that request and concurrent ones wait for it (max 4 s), then answer what is there |
| `/api/state` within the last 120 s | every `POLL_SECONDS` (30) |
| `/metrics`, `/health`, `/` (HTML) | never count as a viewer |

| Setting | Allowed |
|---|---|
| `POLL_SECONDS` | 1–86400 (0 is refused: it would poll beefy in a loop) |
| `VIEWER_SECONDS` | 1 s to a week |

The page fetches `/api/state` every 30 s only while its tab is visible (stops on `hidden`, fetches at once on `visible`); while beefy is up but its data is not live yet it asks again after 5 s (at most 3 times, cancelled when the tab is hidden). It shows "updated HH:MM:SS" (the last poll) and "⚠️ beefy streams/downloads/data unavailable (gate not answering)" when the Waker says up but that part failed (`streams_failed`, `downloads_failed`); not in the first 90 s after a wake (`beefy_starting`: Jellyfin and the arrs start after sshd). The post-update checks read `/api/state`, so each run counts as a viewer for 2 min.

## Page

| Part | Shows |
|---|---|
| Headline | "2 watching (1 transcoding, 1 audio-only) · 1 paused · 2 listening · 4 downloading", or "All quiet": watching = playing Jellyfin streams that are not Music/Audiobook; transcoding = mode transcode, audio-only = transcode (audio); paused = paused Jellyfin streams; listening = Audiobookshelf sessions + playing Jellyfin Music/Audiobook (the same count as the Listening card); downloading = titles in state downloading + audiobook torrents downloading |
| 📊 Resources card (top) | Task-Manager style, one row per figure: meter, value, sparkline of the watcher's last 15 min (beefy only). beefy: CPU (per-core bars, "busiest core 75 %"), RAM, Swap, GPU, Net "↓ 1.9 · ↑ 27 Mbit/s", then one row per pool disk "SSD 1 · 50 % (busy) · R 0.2 · W 1.5 MB/s" with its space "80 % used · 5.4 TB free to the 80 % limit" / "limit 80 % reached" (meter in the Seerr indexer bar's colours: green, yellow from the mover mark, orange, red at the limit; ticks at yellow and limit); a parked HDD: "💤 asleep". Each host in its own box with a bold header: "🖥️ beefy · last minute", "🍓 fastpi · last 10 s"; beefy asleep: header only, "🖥️ beefy · 💤 asleep — not woken for this". fastpi: CPU (per core), RAM, Swap, then one space row per disk (no limit set): "NVMe", "HDD red · downloads", "HDD black · library", each "53 % used · 225 GB free" |
| Listening card | Audiobookshelf sessions plus the Jellyfin Music/Audiobook rows (these are not in Watching) |
| Headroom (top of Watching) | "room for ~2+ more like the heaviest one now · direct plays: ↑ 12 of 48 Mbit/s", see [Headroom](#headroom); everyone sees it, only while beefy's streams are live |
| Titles (admins) | bold before the category in Watching and Listening rows (`title`, `listening.titles`): film `Name`, series/anime `Series S01E03` (`Series` without numbers), music `Artist – Album`, Jellyfin audiobook `Album`, ABS `displayTitle`, other `Name`; rows of different titles are separate for admins and merged back into categories for users |
| Watching / Downloads | one label per kind in both: Movie, Series (`Episode`), Anime, Audiobook, Music, Live TV, Other |
| Watching rows | kind · quality, mode; transcodes add "configured encoder: QSV/software" (Jellyfin's HardwareAccelerationType is the server's encoder setting; a transcode that fell back to software still shows QSV), then four marks "4K ✅ HDR ❌ Subtitles ❌ Audio ✅": ❌ red = this part forces the transcode, ✅ = the part is there and plays as it is, "–" grey = the stream has no such part; hover or tap a mark: what it means and "… at once: up to N (measured 8 Nov)" ("at least N" when every step was fast enough, "Limit not measured yet" before the first measurement); next to them "limit N at once (HDR)" = the lowest measured limit among the red marks (none when nothing is red), then the reasons without a mark as words ("container, bitrate limit, video codec, other"). Direct plays get no marks. Limits: [Transcode limits](#transcode-limits) |
| Under Watching | "≈ 143 Mbit/s · 4 LAN, 3 remote · 4 people on 7 streams" (`watching_summary`, over all Jellyfin streams incl. music/audiobooks; below 1 Mbit/s in kbit/s) |
| beefy load (under that) | "CPU 23 % (Jellyfin 18 %: streams 2.1 %, background: preview images 4.0 %) · GPU 41 % (streams 41 %) · RAM 9.2 / 61 GiB (Jellyfin 1.0 GiB) · ↑ 27 Mbit/s" (`beefy_resources`, live only, also with nobody watching; a figure beefy did not report is left out; each part wraps as a whole). The parentheses name what measured ffmpeg runs account for (parts ≥ 0.1 %); GPU in use with none of it from Jellyfin's ffmpeg: "(not Jellyfin's ffmpeg)" |
| Per stream (under that) | "Stream 2 · 1080p SDR transcode · CPU 0.6 % · GPU 8.3 % · ≈ ↑ 5 Mbit/s" (`stream_loads`, video only; music and audiobooks go to Listening as "Listener n"): CPU/GPU only when the stream's own ffmpeg was measured (direct play has none: no CPU shown, never a share of Jellyfin); "≈ ↑" is the stream's bitrate, not measured traffic; paused: "paused" |
| Listening load | "Audiobookshelf · CPU 0.4 % · RAM 45 MiB · ↑ 96 kbit/s" (`fastpi_load.audiobookshelf`), then "Listener 1 · direct play" per ABS session (`listening.modes`), then the Jellyfin music/audiobook streams |
| Download load (top of Downloads) | "beefy · ↓ 54 MB/s · SAB unpacking · CPU 22 % · RAM 1.1 GiB · disk write 120 MB/s" while a live row downloads or imports, SABnzbd post-processes or ↓ ≥ 0.1 MB/s; "fastpi audiobooks · ↓ 6.8 MB/s · CPU 33 % · RAM 147 MiB" while an audiobook downloads or ↓ ≥ 0.1 MB/s; else hidden |
| Download rows | "~1 h 10 min left · 8.0 GB to download" (longest time, download size left) for downloading, importing, queued, stalled, paused rows and audiobook downloads; not for problems, waiting titles or an "as of" snapshot |
| 🌙 waiting for night | "from 22:05" (fastpi's night-download wake of beefy) or "night window open" (`night_open`); only for live downloads, not for an "as of" snapshot |
| 📅 waiting for release | one folded line at the end of Downloads ("6 movies, 3 series"), rows on tap |
| Refresh failed | page greyed, "⚠️ not updated since HH:MM — reload (sign in again if asked)"; an expired sign-in makes the fetch fail on the SSO redirect. Visible tab only: tried again after 5 s, a second failure reloads the page (renews the sign-in through the SSO), at most once per 2 min (`sessionStorage` `activityReloadAt`) |

`/health` is 503 when the poll loop has stopped or a due poll has not run for 2 × `POLL_SECONDS` + 60 s (Docker marks the container unhealthy, autoheal restarts it).

### Internal routes (Traefik)

`../Traefik/traefik/dynamic/activity-internal.yml`: entry point `internal` (:8080, not published, not in the tunnel), host `traefik` (resolves only inside docker networks), no SSO. No firewall or gluetun rule for activity: Traefik forwards from the addresses already admitted.

| Router | Allows | Backend | Admitted because |
|---|---|---|---|
| `activity-waker` | GET `/activity/waker/status` | Waker 192.168.1.2:9001 | HOST-GUARD admits Traefik 172.24.255.3 |
| `activity-gate` | GET `/activity/gate/*` (the gate allow-lists the contract) | gate 192.168.1.102:8095 | beefy admits fastpi 192.168.1.2 (NAT source) |
| `activity-qbit` | GET `/activity/qbit/api/v2/torrents/info?category=abr`: every `category` value exactly `abr`, the other torrents/info parameters (filter, tag, sort, reverse, limit, offset, hashes, private, includeTrackers, include_trackers, includeFiles) refused | qBittorrent 10.24.25.2:8080 | gluetun admits Traefik 10.24.25.3; qBittorrent skips its login for it |

| `activity-prom` | GET `/activity/prom/api/v1/query` with exactly one `query` (`rust/src/usual.rs` `QUERY`: every other value refused by a generated "any other string" regex, `time`/`timeout`/`limit`/`stats`/`lookback_delta` refused) | Prometheus 192.168.128.3:9090 (`traefik_metrics`) | Prometheus has no login: only this query |

All of them: `ipAllowList` 172.24.255.10 (activity, pinned) only; everyone else 403 (`activity.internal-only`); no access-log lines (`observability.accessLogs: false`, ~850 lines/h of disk log while the page is viewed). Traefik cannot match the raw query string, so `category=abr&category=abr` still passes (harmless); an unknown parameter is ignored by qBittorrent. Route test in a real Traefik: `bash tests/traefik/run.sh` (`activity.qbit-rule` checks the rule text).

`activity-gate` has no `healthCheck` (Traefik would poll beefy regardless of the Waker) and `serversTransport` `activity-gate-no-idle` (`idleConnTimeout: 1s`, `responseHeaderTimeout: 5s`), so Traefik holds no idle connection to beefy even if the gate's `keepalive_timeout 0` went away, and gives up on an unanswered request after 5 s (`activity.gate-transport`). The service's own client closes its connection at its 3 s timeout.

Audiobook downloads: the Audiobook-Requests importer has no download counts, so qBittorrent is read directly, through the route, limited to the one read. Audiobook requests: the importer's `GET /counts` (numbers only), through the `activity-abr` route, which allows only that path.

Answers are parsed into typed fields and grouped at once; raw answers, titles and names are never stored, logged or served. Log lines name only the path and the error (`HTTP 503`, `timed out`).

## Headroom

| Part | Rule (`rust/src/state.rs` `headroom`) |
|---|---|
| N | each running (not paused) transcode with limit L takes 1/L of the GPU; N = floor((1 − Σ 1/L) × the lowest running L), never below 0; one HDR + one subtitles transcode (limits 4, 9) → 2 |
| L of a transcode | its lowest red mark's measured limit ([Transcode limits](#transcode-limits)); no red mark: the 4K limit for a 4K picture, else the subtitles limit; audio only "24 or more" counts as 24 and N shows as "N+" |
| nothing transcoding | N = the limit of the most common kind over the last 30 days in Prometheus (audio only left out): `rust/src/usual.rs`, asked at most hourly and only from a poll (someone viewing), through `activity-prom`; failed: the subtitles limit, no kind named |
| X | bitrate of every remote stream not paused, transcodes included (`watching_summary.remote_kbps`, same bitrate rule as the summary); LAN and VPN streams do not count |
| Y | fastpi's internet upload measured weekly (`UPLOAD_FILE` = `/speedtest/fastpi_upload.prom`, folder `/var/lib/fastpi-speedtest` mounted read-only), written by `../../Server/11-Speedtest/` (Ookla CLI, weekly while beefy sleeps); no result yet: "upload not measured yet" |

## Staleness rule

Streams (Jellyfin sessions) and downloads (queues + request state) are stored separately: a failed queue keeps the streams live, and the other way round. A part counts as fresh when taken 0–90 s ago (a time in the future, after a clock step, is never fresh).

| Waker (`beefy`) | part fresh | Watching | Downloads |
|---|---|---|---|
| up | < 90 s | live | live |
| up | ≥ 90 s or none | ❔ unavailable | last known, "as of HH:MM" |
| asleep (`up: false`, phase idle) | any | 💤 nobody watching | last known, "as of …" |
| waking (phase waking, retrying, power_cycle) | any | ⏳ nobody watching yet | last known, "as of …" |
| broken (the wake failed) | any | ⚠️ unknown | last known, "as of …" |
| unknown | any | ❔ unavailable ("beefy state unknown") | last known, "as of …" |

"as of" shows the time today, "yesterday HH:MM", else weekday and date.

The last downloads are kept in the volume `activity_data` (`/data/last.json`, `{"v":2,"downloads":{…}}`; a version-1 file is read once; written when the downloads change, else every 10 min, and when the clock went back), so "as of" survives a restart.

## Categories

| Field | Values |
|---|---|
| kind | by the Jellyfin item type: `Movie`, `Episode` (series), `Anime`, `Music` (Audio), `Audiobook` (AudioBook), `Live TV` (TvChannel, LiveTvChannel, Program, LiveTvProgram), `Other` (music videos, trailers, …); quality only when a video stream is known |
| quality | `4K HDR`, `4K SDR`, `1080p HDR`, `1080p SDR`, `720p`, `SD`: height ≥ 2000 or width ≥ 3800 → 4K, ≥ 1000 / 1900 → 1080p, ≥ 700 / 1260 → 720p (width catches letterboxed films); HDR = VideoRangeType HDR10/HDR10+/DOVI*/HLG; queue items: Radarr/Sonarr resolution, HDR from the custom format names (HDR, DV, Dolby Vision, HLG); waiting requests have no quality yet |
| mode | `direct play`, `direct stream`, `transcode`, `transcode (audio)` (Transcode with `IsVideoDirect`) |
| marks (transcodes) | always the four parts in this order, from `TranscodeReasons` and the playing file: **4K** applies when the picture is 4K (as the quality label: height ≥ 2000 or width ≥ 3800), red when Jellyfin converts the picture itself (Video*NotSupported except the range type, RefFrames, ContainerBitrateExceedsLimit); **HDR** applies when `VideoRange`/`VideoRangeType` is HDR, red on `VideoRangeTypeNotSupported` (tone-mapping); **subtitles** applies when `PlayState.SubtitleStreamIndex` ≥ 0, red on `SubtitleCodecNotSupported` (burn-in); **audio** applies when the file has an audio stream, red on Audio*/SecondaryAudio reasons. A red reason makes its part apply even without the stream data. Each mark carries its part's limit from the limits file; the stream's `limit` is the lowest among the red ones. Not in the metrics |
| reasons (transcodes) | from `TranscodingInfo.TranscodeReasons`: `video codec` (Video*, RefFrames, Anamorphic, Interlaced), `container`, `subtitles` (burn-in), `HDR tone-mapping` (VideoRangeType), `bitrate limit` (ContainerBitrateExceedsLimit, Video/AudioBitrateNotSupported), `audio` (Audio*, SecondaryAudio), `other` |
| accel (video transcodes) | `TranscodingInfo.HardwareAccelerationType` (the server's encoder setting): `QSV`, `VA-API`, `hardware` (any other), `software` (`none`); null = not reported |
| state | `downloading`, `importing`, `queued`, `stalled`, `paused`, `waiting for night`, `waiting for release`, `problem` |

| Source | Rule |
|---|---|
| Jellyfin sessions | only sessions with a playing item; paused = `PlayState.IsPaused` |
| Anime | Sonarr `seriesType == "anime"`: queue items by their series, playing episodes by series name or series folder in the item path, requests by tmdb id; unknown → `Episode` |
| Queue state | see the table below; a title with several records shows the highest: problem > stalled > importing > downloading > queued > paused > waiting for night |
| Night window | `night-waiting.json` `low_tariff` → `night_open` (22:00–06:00 and Sundays, night-downloads.py on beefy); the page shows "from 22:05" (fastpi's night-download wake of beefy) while closed |
| Requests | `request-state.json`: `unreleased` + `noRelease` → waiting for release; `canWait` → waiting for night; titles already in its `queue` are counted from the arr queues |
| Series counts | queue: distinct series, seasons, episode records; waiting for night: missing episodes of the monitored seasons (specials skipped) |
| beefy load (`beefy_resources`, live only) | `/beefy/resources.json`, written every 60 s by beefy's idle watcher (beefy repo `Server/8-Idle-Watcher.md`, Observability), averaged over its last cycle: `cpu_pct` whole host (`/proc/stat`); `jellyfin_cpu_pct` the Jellyfin container's cgroup CPU time (transcodes included) as a share of the whole host; `gpu_pct` the busiest engine of the iGPU (i915 PMU busy counters, what `intel_gpu_top` reads); `mem_used_bytes`/`mem_total_bytes` MemTotal − MemAvailable / MemTotal; `jellyfin_mem_bytes` its cgroup memory without inactive page cache; `up_kbps` everything beefy's NIC sends (streams through fastpi and the tunnel, seeding; buffering clients pull faster than the stream bitrate). Used only when written 0–180 s before the poll (30 s of clock skew allowed) and `v` 1; a percentage outside 0–100 is dropped; missing or old figures only drop the row (one log line per change) |
| Watch summary (`watching_summary`, live only) | `bitrate_kbps`: sum over the playing, not paused sessions (transcode: `TranscodingInfo.Bitrate`, else the video stream's plus the selected audio stream's `BitRate`); `lan`/`remote`: sessions by `RemoteEndPoint`: an address in `TUNNEL_PEERS` (default `172.24.0.1`) = remote; else private, loopback, link-local (zone ignored), 100.64/10, fc00::/7 = LAN (home, VPN), public = remote. Why the tunnel rule: internet clients come through the Cloudflare tunnel to Traefik from the docker gateway 172.24.0.1; Jellyfin trusts only 192.168.1.2 as proxy, stops at that unknown hop and reports 172.24.0.1 for every internet client. The cleaner fix is adding 172.24.0.1 to Jellyfin's known proxies on beefy (owner decision: it also changes Jellyfin's own remote bitrate rules and client IPs); then `TUNNEL_PEERS` can be emptied (`off` is not a value: set an unused address); `people`: distinct `UserId`. Addresses and ids are read in the poll and dropped with the session list: never stored, logged or served |
| Time and size left | per Downloads row: `eta` = the longest Radarr/Sonarr `timeleft` (seconds), `left` = `sizeleft` summed over the row's downloads (download size in bytes; a season pack on several episode records counts once, by download id); audiobooks: qBittorrent `eta` (longest finite) and `amount_left` of the downloading torrents |
| Listening | ABS open sessions (and share sessions) synced within 5 min (ABS keeps stale sessions open 36 h); per session its `playMethod` (0 direct play, 1 direct stream, 2 transcode, 3 local, else other). Per-listener traffic is not measurable (one container, one network counter): not shown |
| Per stream (`stream_loads`, live only) | one row per playing Jellyfin session: kind, quality, mode, paused, `kbps` = the bitrate of Watch summary (paused: none); `cpu_pct`/`gpu_pct` from `resources.json` `streams` (the idle watcher's per-ffmpeg figures, keyed by sha256 of the input file): matched by the hashed `NowPlayingItem.Path`; two sessions on one file get none (cannot be told apart); the keys are used in the poll and dropped. Per-stream network is not measurable: every stream reaches Jellyfin through fastpi (one peer, shared keep-alive connections), so the page shows the bitrate with "≈" |
| beefy attribution (`beefy_resources`) | `streams_cpu_pct`/`streams_gpu_pct`: all stream ffmpeg summed (matched or not); `background`: Jellyfin's other ffmpeg/ffprobe by job (`preview images` = trickplay, `chapter images`, `intro/credits detection`, `keyframe extraction`, `media probing`, `other ffmpeg`; a word beefy sends that is not in this list = `other ffmpeg`), from their arguments, no titles. Not from Jellyfin `/ScheduledTasks` (another gate path and API key for no extra figure) |
| Resources card (`beefy_resources`, live only) | idle watcher v1.10.0: `cores_pct` per logical CPU; `swap_*`; `down_kbps` NIC rx; `disks`: `kind` ssd/hdd (kernel rotational flag), `n` per kind by mount point, `busy_pct` (io_ticks), `read_kbps`/`write_kbps`, `used_bytes`/`total_bytes` (statvfs of the branch, does not wake a parked HDD), `yellow_pct`/`orange_pct`/`limit_pct` (70/75/80 SSD, 80/85/90 HDD, the indexer bar's), `asleep` (HDD: spin-state log matches untouched counters), `busy_hist`; `hist` last 15 cycles of CPU, RAM %, GPU, ↓, ↑. Unknown disk kinds, n outside 1–16, used > total are dropped; at most 60 history points; file limit 16 KiB |
| beefy downloads (`beefy_resources`) | `dl_cpu_pct`/`dl_mem_bytes` SABnzbd + qBittorrent + their VPN cgroups; `dl_down_kbps` what the VPN tunnel receives (both clients; not split per client or per download); `disk_write_kbps` writes to the data disks; `sab_post` `unpacking`/`verifying` from SABnzbd's running unrar/7-Zip/par2. Per-download speed: not shown (needs the SABnzbd and qBittorrent APIs through the gate; the rows already show time and size left) |
| fastpi load (`fastpi_load`) | Telegraf's docker input in InfluxDB (bucket `rpi`, every 30 s), one Flux query per poll (~40 ms; plain equality filters only, `contains()` took 4.5 s): CPU = `usage_total` rate ÷ `n_cpus` (share of fastpi), RAM = `usage` − `inactive_file`, traffic = `tx_bytes`/`rx_bytes` rate over the last two samples (90 s window). `audiobookshelf`: its container, ↑ = everything it sends (to Traefik). `downloads`: `MOUSE_DOWNLOAD_CONTAINERS` (`gluetun_mouse qbittorrent_mouse sabnzbd`) summed, ↓ = what `gluetun_mouse` receives (the others share its network). `host` (same query): Telegraf's `cpu` (busy = 100 − `usage_idle`, `cpu-total` and per core, agent interval 10 s), `mem` (`total` − `available`), `swap`, `disk` at `/rootfs`, `/rootfs/mnt/seagate-red`, `/rootfs/mnt/seagate-black` (`disks`: `nvme`, `seagate-red`, `seagate-black`, via Telegraf's `/:/rootfs` mount; total = used + free, as df; a disk without both figures is left out). No network row for fastpi: Telegraf and node-exporter only see their own container's interfaces |
| Audiobook requests (`audiobook_requests`) | importer `/counts`, per requested book (several requesters = 1): `open` = requested, no download yet (also open manual requests); `failed` = not downloaded, nothing under way, a job failed (no torrent within 1 h, wrong category, never appeared). Rows: "📚 Audiobook · requested, no download yet", "⚠️ Audiobook · request failed, no download found"; zero = no row; unavailable: "❔ audiobook requests unavailable" |
| Audiobook downloads | qBittorrent category `abr`: downloading = downloading, stalledDL, metaDL, forcedDL, forcedMetaDL, allocating, checkingDL, moving, checkingResumeData; queued = queuedDL; paused = stoppedDL, pausedDL; problem = error, missingFiles; seeding and finished ones are not counted |

Radarr/Sonarr v3 queue records (`trackedDownloadState`, `trackedDownloadStatus`, `status` from the download client), first match wins:

| Record | State |
|---|---|
| tracked state `imported` or `ignored` | not shown (done) |
| tracked state importBlocked, failedPending, failed; tracked status `error`; status `failed` | problem |
| tracked state importPending, importing; status `completed` | importing |
| status `paused`, download id in `night-waiting.json` | waiting for night |
| status `paused`, otherwise (paused by hand) | paused |
| status `queued` (client queue) or `delay` (delay profile) | queued |
| status `warning` (e.g. stalled, no connections) or `downloadClientUnavailable`; tracked status `warning` | stalled |
| anything else | downloading |

Gaps are flagged in `downloads_gaps` and named under Downloads: `truncated` (a queue reports more records than its page: `pageSize` 200 Radarr / 500 Sonarr, fixed by the gate contract), `series_unavailable` (no anime, no season counts; also `streams_series_unavailable` for the streams), `night_unavailable` (night-held items show as paused). Each also gets one log line per change ("beefy poll incomplete: …").

## Transcode limits

How many streams of each kind beefy transcodes at once, each copy at least 1.2× realtime (one copy alone: 4K 6.4×, HDR 5.7×; the iGPU's video engine is the limit, copies share it evenly): measured on beefy by `transcode-limits` (beefy repo `Docker/Jellyfin/transcode-limits/`, monthly, first Sunday 04:48, only when nobody watches), Jellyfin's own ffmpeg command per kind.

| Kind (mark) | Streams at once | Ran out | Measured |
|---|---|---|---|
| 4K HEVC SDR → 1080p (4K) | 5 (6 too slow: 1.03×) | GPU (100 %, CPU 8 %) | 2026-12-04, iHD 26.3.5, Jellyfin 12.4.0 |
| 4K HDR → 1080p SDR, tone-mapping (HDR) | 4 (5 too slow: 1.10×) | GPU (100 %, CPU 9 %) | 2026-12-04, iHD 26.3.5, Jellyfin 12.4.0 |
| 1080p H.264, picture subtitles burned in (subtitles) | 9 | GPU (100 %, CPU ≤ 10 %) | 2026-12-04, iHD 26.3.5, Jellyfin 12.4.0 |
| audio only: video copied, EAC3 → AAC (audio) | 24 or more (the most the test tries; nothing ran out) | none | 2026-12-04, iHD 26.3.5, Jellyfin 12.4.0 |

| Part | Where |
|---|---|
| beefy | `/var/lib/transcode-limits/limits.prom` (`beefy_transcode_limit_streams{part}`, `_capped`, `_measured_timestamp_seconds`, `_bottleneck_info`, `_run_result{result,reason}`, `_run_info{jellyfin,driver}`); a part not measured in a run keeps its last value |
| fastpi | `beefy-idle-pull` (every 5 min while beefy is awake, `Server/4-Security-Monitoring/`) validates it and copies it to `beefy_transcode_limits.prom` (digest section 📏 on the day of a measurement) and to `/var/lib/beefy-transcode-limits/`, mounted read-only at `/limits`; the service reads `LIMITS_FILE` on every poll (≤ 16 KiB, unknown lines ignored), no restart after a new measurement |
| Test transcodes (checks of this page) | on beefy: `~/Projects/Docker/Jellyfin/transcode-limits/test-transcodes.py start` (4K HDR + picture subtitles and an audio-only play as `canary-test`, 15 min), `… stop` |

## Gate path contract

The gate on beefy (`activity-gate`, port 8095; 8097 is jellyfin-popular) allow-lists exactly these GET paths (query strings included) and injects the API keys; fastpi holds none. Source of truth: `rust/src/beefy.rs` (`PATH_*`).

| Path on the gate | Upstream | Needed |
|---|---|---|
| `/jellyfin/Sessions?ActiveWithinSeconds=60` | Jellyfin `/Sessions` | yes |
| `/seerr/request-state.json` | Seerr bar `/srv/appdata/indexer-bar/request-state.json` | yes |
| `/seerr/night-waiting.json` | Seerr bar `/srv/appdata/indexer-bar/night-waiting.json` | no (night-held items show as paused, flagged) |
| `/radarr/api/v3/queue?pageSize=200&includeMovie=true` | Radarr | yes |
| `/sonarr/api/v3/queue?pageSize=500&includeSeries=true&includeEpisode=true` | Sonarr | yes |
| `/sonarr/api/v3/series` | Sonarr, only when an episode plays or a series request waits | no (no anime, no series counts, flagged) |
| `/beefy/resources.json` | `/run/beefy-activity/resources.json` (beefy's idle watcher; numbers, hashed file keys and fixed job words, ~500 B, read with a 4 KiB limit) | no (no load row) |

Paths are asked side by side (the series list after the others, only when needed). Per poll: the Waker once, then one request per path.

| Path | Read |
|---|---|
| `/sonarr/api/v3/series` (the largest answer, ~100 KB) | only when needed, then kept as an index (anime titles and folders as keyed hashes, ids, missing counts; no titles) and read again after 30 min, or once when the Sonarr queue or a request names a series the index does not know |
| `/seerr/request-state.json` (~17 KB) | conditional: `If-None-Match` with the last ETag (nginx serves it as a static file); a 304 reuses the cached copy | Sessions failing = no new streams for that tick; request state or a queue failing = no new downloads for that tick (the last ones stay, "as of"). One log line per change names the failed paths.

## Secrets

| File | Owner, mode | What |
|---|---|---|
| `secrets/abs_api_key` | 65060, 0400 | copy of `../Audiobook-Requests/secrets/abs_api_key` (ABS key `audiobook-importer`; `/api/sessions/open` needs admin) |
| `secrets/influx_token` | 65060, 0400 | InfluxDB token `activity read (rpi bucket)`: read bucket `rpi` only. New one: `docker exec influxdb influx auth create --org myorg --read-bucket <rpi bucket id> --description "activity read (rpi bucket)" --json \| jq -r .token` |

Rotation: `sudo install -o 65060 -g 65060 -m 0400 <new file> secrets/<name>`; read on every use, no restart.

## Owner steps

Authentik application `Activity` (groups `homelab-admins`, `homelab-users`, `../Authentik/scripts/provision-admin-sso.py` §10) is live. Left: the public hostname (the tunnel's routes are dashboard-managed; no API token for them).

| # | What | How | Check |
|---|---|---|---|
| 1 | Cloudflare public hostname | Zero Trust → Networks → Tunnels → `fastpi` → Public Hostname (published application routes) → Add: subdomain `activity`, domain `holy-grail.ch`, service `HTTPS` `192.168.1.2:443`, TLS → No TLS Verify on (as `specs`, `wiki`) | `curl -s -o /dev/null -w '%{http_code} %{redirect_url}\n' https://activity.holy-grail.ch/` from outside → `302 https://sso.holy-grail.ch/…` |
| 2 | WAN probe | add `https://activity.holy-grail.ch/` to job `blackbox-wan-gated` in `../grafana/prometheus/prometheus.yml`, `SERVICES=prometheus ../_global/scripts/update-project.sh Docker/grafana recreate` | `probe_success{job="blackbox-wan-gated",instance="https://activity.holy-grail.ch/"}` = 1 |

LAN and VPN work already (AdGuard wildcard; LAN probe in `blackbox-gated`).

## Operations

| What | Command |
|---|---|
| Build + deploy | `flock ~/.cache/claude-work/rust-build.lock Docker/_global/scripts/update-project.sh Docker/Activity build` (cargo test runs in the build) |
| Black-box suite (fakes for Waker, gate, ABS, qBittorrent, InfluxDB; ~1 min) | `bash tests/blackbox/run.sh` (binary from `activity:local`), `run.sh image IMAGE`, `run.sh bin BINARY` |
| Page tests (headless Chromium, `/api/state` from fixtures; Playwright from `PLAYWRIGHT`, global, or `~/Documents/development/LoyaltyCards`) | `node --test tests/page/page.test.cjs` |
| Customization checks | `Docker/_global/scripts/post-update-check.sh Activity` |
| State | `docker exec traefik wget -qO- http://activity:8080/api/state` |
| Rollback | `update-project.sh` rolls back on a failed check; remove: `docker compose down` here, delete `../Traefik/traefik/dynamic/activity.yml` and `activity-internal.yml`, the `activity` job and the networks `activity_metrics`, `activity_influx` in `../grafana`, the InfluxDB token |

## Metrics

Last-known values (from the last poll, `activity_last_poll_timestamp_seconds`; nothing is refreshed while nobody views): `activity_viewer_active` (1 = page viewed within 120 s, polling), `activity_beefy_up` (1/0, absent = unknown), `activity_beefy_snapshot_age_seconds`, `activity_watching_streams`, `activity_streams{kind,quality,mode}`, `activity_downloads{state,kind,quality}` (titles), `quality="unknown"` = no quality known (waiting requests, a stream or queue item without resolution), `activity_watching_bitrate_kbps`, `activity_watching_location{location}` (lan, remote), `activity_watching_people`, `activity_transcode_reasons{reason}`, `activity_transcodes{accel}`, `activity_listening_sessions`, `activity_audiobook_requests{state}` (open, failed), `activity_audiobook_downloads{state}` (downloading, queued, paused, problem). Job `activity` in `../grafana/prometheus/prometheus.yml`.

No alerts on these: without a viewer the data is stale by design, and with one the page shows the failure itself. The service down is `TargetDown`/`ContainerDown`; broken routes show in the post-update checks (`activity.waker-route`, `activity.qbit-route`).
