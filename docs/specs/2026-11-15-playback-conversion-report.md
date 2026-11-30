# Who converted what, on which device, and why (owner 2026-11-15)

## Why
The owner wants to see when someone's playback is converted on the server instead of played directly (direct play), who it was, on which app/device, and Jellyfin's reason — in the morning Telegram summary AND on the Grafana morning page. Example case: a user in a browser on an iPhone got an episode converted with HDR turned into SDR (reasons: ContainerNotSupported, VideoCodecTagNotSupported).

## Method classes (per playback, the "worst" seen during it)
| method | meaning | Jellyfin |
|---|---|---|
| direct | file played as is | PlayState.PlayMethod = DirectPlay |
| remux | container repackaged, picture and sound copied | DirectStream, or Transcode with TranscodingInfo.IsVideoDirect and IsAudioDirect true |
| audio | picture copied, sound converted | Transcode with IsVideoDirect true, IsAudioDirect false |
| video | picture converted (the expensive one; may also lose HDR) | Transcode with IsVideoDirect false |
Order for "worst": video > audio > remux > direct. `hdr_to_sdr` = "yes" when method is video and the source video range is not SDR and the output is SDR (tone mapping) — derive from the item's media stream VideoRangeType vs TranscodingInfo (document the rule used).

## Contract (beefy playback-watch → playback.prom → fastpi beefy_playback.prom → Prometheus)
- `jellyfin_playback_plays_24h{method="direct|remux|audio|video"}` gauge: playbacks STARTED in the last 24 h by method (all four always present, 0 allowed).
- `jellyfin_playback_converted_info{user, client, device, title, method, reasons, hdr_to_sdr, started}` gauge = 1: one series per playback with method audio or video started in the last 24 h, newest 20 only. `title` = "Series S01E02" or "Film (year)"; `reasons` = Jellyfin TranscodeReasons joined with "," (raw names); `started` = unix seconds as a string; `client` = Jellyfin Client (e.g. "Jellyfin Web"), `device` = DeviceName (e.g. "Safari iPhone"); `user` = Jellyfin user name (never an email). Label values escaped per the Prometheus text format.
- A playback = one Jellyfin session+item pair from first seen playing to stop/disappear (gaps < 5 min = same playback; seeks don't make new playbacks).

## beefy side (playback-watch, Docker/Jellyfin/playback-watch, Python, tests in the folder)
- Record each playback in `~/.local/state/playback-watch/plays.jsonl` (mode 0600, kept 90 days): start, end, user, client, device, title, item id, method, reasons, hdr_to_sdr, source video codec/range, output codec, bitrate. No IPs.
- Write the two metrics above into playback.prom with the existing ones.
- `playback-watch report --plays [--since 7d]`: table of playbacks with method and reasons, conversions first; README + CLI help + completion (if the tool has completion) updated.
- Docs: Jellyfin README "Playback watch" section; CUSTOMIZATIONS row if the check registry needs one; post-update check if sensible.

## fastpi side (Docker/grafana)
- Daily digest (prometheus/rules/daily-digest.yml, Telegram "Morning summary"): new section "🎞️ Playback (last 24 h)": one line counts "14 plays: 11 direct · 2 repackaged · 1 sound converted · 0 picture converted"; then one bullet per audio/video conversion (newest first, max 6, "…" beyond): "<user> · <client> on <device> · <title> · picture converted (<plain English reasons>[, HDR → SDR])". Reasons in plain English (map the common Jellyfin TranscodeReasons: ContainerNotSupported "file format", VideoCodecNotSupported "picture codec", VideoCodecTagNotSupported "picture codec tag", AudioCodecNotSupported "sound codec", VideoRangeTypeNotSupported "HDR type", ContainerBitrateExceedsLimit "bitrate limit", SubtitleCodecNotSupported "subtitles burned in", VideoBitDepthNotSupported, VideoProfileNotSupported, AudioChannelsNotSupported…, unknown → raw). No section when there were 0 plays and the metrics are missing → "no data" line, not an error. Keep the plain-English style of the existing digest. Escape label values (html).
- Prometheus rule tests (prometheus/tests/*_test.yml, promtool via the repo's ctest wrapper) for the new section; alertmanager routing tests unaffected.
- homelab-morning dashboard (provisioning/dashboards/homelab-morning.json), row "Jellyfin playback": stat tiles for the 4 counts (24 h) and a table "Converted (24 h)" (user, app, device, title, how, reasons, HDR→SDR, time), phone-friendly like the rest. Grafana checks: README row + `grafana.dashboards` DB check.
- Docs: grafana README (digest sections list, morning view).

## Done when
Both sides tested (beefy unit tests; fastpi promtool rule tests + dashboard JSON lint), deployed (playback-watch service restart on beefy — not during 03:55–04:45; Prometheus reload + Grafana provisioning on fastpi), a real playback shows up end to end (owner can test), committed (two repos, project prefixes), pushed after gitleaks.
