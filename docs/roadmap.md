# Roadmap (fastpi)

| Feature | Status |
|---|---|
| Network inventory: NetAlertX (new LAN devices) + nightly nmap port baseline, alerts via Alertmanager ([spec](specs/network-inventory.md)) | 🔨 built 2026-12-23; next: RAM check after a week, owner reviews the port baseline |
| News + CVE restored 2026-12-17 (owner: management showcase): Miniflux (news), Vulnerability-Lookup (cve), CVE-Techstack, as of November; feeder passes only at night (22:30, 01:00, 03:30, 05:45) | ⏸️ paused 2026-12-18 (owner: showcase done): containers down, timers off, route and SSO apps out, data kept; re-enable: Miniflux README "Paused" |
| Update automation: OS packages, tower updater, rebuild list, version bumps, beefy engine ([spec](specs/update-automation.md)) | 🔨 bump tool and beefy engine updater built 2026-11-30, Docker engine 29.10.1 on fastpi and beefy 2026-12-01, digest lines + Docker Hub login + 7-day lockfile wait 2026-12-04; next: first real runs Sun 6 Dec (fastpi 00:47, beefy 04:27), ✋ beefy token (By hand) |
| Tower weekly maintenance wake: backup-local, flash backup and updater run weekly, tower powers off after ([spec](specs/tower-weekly-maintenance.md)) | 🔨 built 2026-12-17 (timer Sat 03:20, alert 8 days); real wake verified 2026-12-17; next: first scheduled run Sat 19 Dec |
| Navidrome PoC on fastpi with Authentik SSO incl. phone apps ([spec](specs/navidrome-poc.md)) | 🔨 live; Feishin done 2026-11-24; phone = Finamp (next line); next: the real library, today only on an offline HDD (owner 2026-12-27); ✋ connect it (By hand) |
| Audiobooks: complete metadata, author photos, matching series covers ([spec](specs/audiobook-metadata.md)) | 🔨 live 2026-12-17; photos (11) and catch-up (59) applied 2026-12-17; next: real check on the next series download |
| Activity: titles for admins + headroom line (transcodes left, upload left) ([spec](specs/activity-titles-headroom.md)) | ✅ done 2026-12-15 (upload measured weekly, `Server/11-Speedtest/`) |
| ai-server: Traefik route `ai.holy-grail.ch` for Open WebUI ([spec in HomeLab-AI-Server](https://github.com/tomigorn/HomeLab-AI-Server/blob/main/docs/specs/ai-stack.md)) | ✅ live 2026-12-14 (Traefik → ai-server over mutual TLS `:3443`/`:8443`, direct HTTPS without Cloudflare, see [ai-direct-https](specs/ai-direct-https.md)) |
| Home-Assistant: hass-oidc-auth 1.2.1 → 1.4.0, SSO login straight into HA without the "Continue on this device" page ([spec](specs/archive/ha-oidc-1-4.md)) | ✅ done 2026-12-24 (real canary login passes, smoke green; app login not used) |
| Home-Assistant: Zigbee dongle firmware 20210708 → 20250321, transmit power, position, before/after scans ([spec](specs/archive/zigbee-dongle-firmware.md)) | ✅ done 2026-12-24: firmware 20250321, default 9 dBm (16/18 dBm no better), dongle moved, weak links 17–27 → 79–254, IKEA 2 always-on router |
| Home-Assistant: live check for automations, fire + see the entity change + restore ([spec](specs/archive/ha-live-check-v2.md)) | ✅ live 2026-12-23 (no stored token: real canary SSO login per run, sessions deleted after) |
| Home-Assistant: ai-server plug in totals, uptime, dashboard (wall power per AI activity) | ✅ 2026-12-14 |
| Home-Assistant: doorbell ring detection | ⏸️ parked 2026-12-22 (may never be done): no promising Zigbee ring sensor on AliExpress, Galaxus or Amazon; the TS0210 vibration sensor at the bell was out of reliable range, now on the server cabinet |
| Second always-on node (watchdog + backup DNS on the spare Pi 3B, or a new box) (notes page `second-always-on-node`) | ⏸️ not yet (owner 2026-12-27) |
| AI-Server-Waker on :9003: 30 min idle off, web wake, HA plug-cycle fallback (`switch.ai_socket`) ([spec](specs/ai-server-waker.md)) | 🔨 waker 1.0.0 live, wake gate on the route since 2026-12-14 (`9003` allowed for Traefik), HA cycle + alerts ready; idle off armed 2026-12-17 (`DRY_RUN=0`, keep-awake removed); cold wake tested 2026-12-17: WoL, model loaded after 194 s / 199 s, no plug cycle, page then at Open WebUI's sign-in (one click to the chat) |
| Navidrome: Finamp with Quick Connect on music.holy-grail.ch/jellyfin ([spec](specs/navidrome-finamp.md)) | 🔨 built and verified 2026-11-30 (0.65.0, route live); next: ✋ owner test on a phone (By hand) |
| AI chat: second factor every 7 days per device, 7-day sessions, lockout on `ai-authentication` with the point given back after an accepted code ([spec](specs/ai-mfa-sessions.md)) | ✅ live 2026-12-14, 7 days and give-back 2026-12-16 |
| SSO without Cloudflare: `sso.holy-grail.ch` direct for every login, AppSec WAF, worldwide with an impossible-travel check and new-country alert, AI back on `sso`, `auth` host retired ([spec](specs/sso-direct.md)) | ✅ live 2026-12-14; ✋ delete the unused tunnel hostname (By hand) |
| SSO dashboard: subgroups for Media (TV, Audiobooks, Music, General) and Utilities (Services, Documentation), Tracker → My ratings ([spec](specs/sso-dashboard-subgroups.md)) | 🔨 live 2026-12-14; next: ✋ owner look at the whole dashboard, desktop + phone (done-list 1, 3), then archive |
| fastpi: automatic reboot only when required, Sun 04:30, boot check with Telegram summary ([spec](specs/fastpi-auto-reboot.md)) | ⚠️ 2026-12-19 bug: containers HUP-reloaded via `docker kill -s HUP` are flagged "manually stopped" and do not come back after a reboot, no alert; now.md header falsely reads as "batch running" (item 13); 🔨 fix 2 live 2026-12-19 (reload rule, `ContainerRestartBlocked`, boot-time container restore, now.md check; verifier pass); next: item 7 at the next real reboot (boot-check Telegram, no container missing) |
| Authentik: `scripts/vpn-tiles-browser-test.sh` fails (`VPN_TILES_FAIL`, seen 2026-12-22 on Authentik 2026.11.1, same with the test file from before that day; `titleOnTop` false in the `outside` run): find out whether the VPN hint on the start page or the test is wrong | 📋 |
| Audiobooks: library and report page send a visitor without an ABR session to the ABR login instead of "Could not load (401)" ([spec](specs/archive/audiobook-problem-reports.md) follow-up) | 📋 |
| Audiobook requests: check the library first, show "already in the library" and block a request for the same book in the same language ([spec](specs/audiobook-library-check.md)) | ✅ live 2026-12-17; open: Audiobookshelf link checked with a real ABS account (done-list 4) |
| Authentik: customizations as blueprints, one at a time, re-applied and checked after every upgrade ([spec](specs/authentik-blueprints.md)) | 🔨 steps 1–7 live 2026-12-19 (6 files, `apply-blueprints.sh`, check `authentik.blueprints`); next: retire each script after one survived upgrade, then step 8 dashboard/brand (last) |
| fastpi + beefy: drop InfluxDB, keep Prometheus only ([spec](specs/drop-influxdb.md)) | 📋 owner yes 2026-12-23, after the HA/Zigbee work; `usage` events to SQLite |
| Cup: switch back from our own image `cup:3.6.0-pr184` to the official `ghcr.io/sergi0g/cup` (fastpi Cup + cup-agent-fastpi, and beefy's cup-agent: beefy `Docker/CUSTOMIZATIONS.md` "Cup-Agent") when a release newer than v3.6.0 contains PR #184 (sergi0g/cup#179; steps `Docker/CUSTOMIZATIONS.md` "Cup") | 📋 waiting for upstream (no automatic watch: Cup cannot track a local image; check `https://github.com/sergi0g/cup/releases` whenever Cup is touched) |
| fastpi + beefy: weekly release check for hand-installed binaries (rest-server, restic), a digest line when a newer release exists | 📋 owner yes 2026-12-23 |
| FB-34 (bug-hunt): firewall + SSH change, details in the private notes (report 2026-11-24) | 📋 owner 2026-12-27: do it attended, second SSH session open (still yes-first at the apply) |
| SSO impossible travel: also alert on a blocked sign-in (right password from far away), same Telegram + email alert, matcher in `Authentik/scripts/sso-geo-policy.py` ([spec](specs/sso-direct.md)) | 📋 owner yes 2026-12-27 |
| Audiobook metadata: series line checked visually within one publisher (design changes), own follow-up spec ([spec](specs/audiobook-metadata.md)) | 📋 owner yes 2026-12-27 |
| Audiobook metadata: Wikipedia author image only when Commons says it depicts the person, small follow-up ([spec](specs/audiobook-metadata.md)) | 📋 owner yes 2026-12-27 |
| Backups on tower's 6 TB HDD: fastpi and beefy back up there (append-only REST server, retention over SFTP, tower woken at 03:55), full read check monthly ([spec](specs/backups-on-tower.md)) | 🔨 built 2026-12-28 (both backups and retention ran against tower by hand); next: first unattended night 2026-12-29, then delete the old copies (fastpi `/var/lib/beefy-backup`, beefy `~/backups/fastpi-restic`) on 2027-01-11 with the owner's yes; offsite copy still open (tower roadmap) |

## Open questions

- none

## By hand

- ✋ Navidrome real library: connect the offline HDD with the music (to fastpi or the computer) and tell me; then size, track count and the copy to `/mnt/seagate-black/library/music` follow. Why: the library is not online anywhere yet ([spec](specs/navidrome-poc.md)).
- ✋ (only when News + CVE are re-enabled) Cloudflare: add the public hostnames `news.holy-grail.ch` and `cve.holy-grail.ch` again (Zero Trust → Networks → Tunnels → the fastpi tunnel → Public hostnames, same service as the other hostnames). Why: deleted 2026-11-22 with the decommission; News + CVE are back since 2026-12-17 and work on the LAN.
- ✋ Cloudflare: delete the unused public hostnames `sso.holy-grail.ch` (and `ai.holy-grail.ch`) in Zero Trust → Networks → Tunnels → the fastpi tunnel → Public hostnames; keep the DNS records (they are the direct CNAMEs now). Why: both are DNS only since 2026-12-14, the tunnel routes get no traffic ([spec](specs/sso-direct.md))
- ✋ Cloudflare: remove the public hostname `due-dates.holy-grail.ch` (Zero Trust → Tunnels → Public hostnames). Why: the page stays LAN/VPN only ([spec](specs/archive/due-dates-page.md)).
- ✋ Hardware inventory: fill in purchase date, price (CHF), shop, warranty end and location in `Docker/Server-Specs/inventory.toml`, plus the open models; the notes page `hardware-inventory` lists what is missing under "For the owner". Why: only receipts and shop accounts know it ([spec](specs/archive/hardware-inventory.md)).
- ✋ Finamp on your phone: install Finamp, server `https://music.holy-grail.ch/jellyfin`, Quick Connect, approve the code in the browser at `https://music.holy-grail.ch/` (user menu → Quick Connect), download an album, play it in flight mode. Why: no script can run the real app ([spec](specs/navidrome-finamp.md), Navidrome README "Phone: Finamp").
- ✋ SSO unlink block, item 2: sign in to Jellyfin once with Holy Grail in the browser and once with Quick Connect (TV or phone), both must still work. Why: the Traefik 403 rules sit next to the login routes ([spec](specs/archive/sso-unlink-block.md)).
- ✋ Telegram alert links: tap the "Details" link in one real Telegram alert (behind SSO); the verifier could not open Grafana ([spec](specs/archive/telegram-owner-only.md)).
- ✋ Docker Hub token for beefy: hub.docker.com → Account settings → Personal access tokens → new token, access "Public Repo Read-only"; on beefy `~/Projects/Docker/_global/secrets/dockerhub.env` with `DOCKERHUB_USER=<name>` and `DOCKERHUB_TOKEN=<token>`, `chmod 600`. Why: beefy pulls anonymously and shares the 100/h limit with fastpi; the next run logs in by itself ([spec](specs/update-automation.md)).
- ✋ Optional: drop the now unused allow entry `Bash(python3 /home/pi/reports/_web/mkreport.py *)` from `~/Projects/.claude/settings.json` (permissions are your call).

## Done

- ✅ Home-Assistant: Grundriss view, floor plan with live values, windows, batteries and devices (2026-12-24) → [spec](specs/archive/ha-floorplan.md)
- ✅ Bug-hunt: attended applies (per-app networks S1, edge healthchecks, network ranges, DNS fallback) and the lows on fastpi + beefy (2026-12-23) → [spec](specs/archive/bug-hunt-attended.md)
- ✅ Audiobooks: problem reports from the library page, Telegram + admin page (2026-12-23) → [spec](specs/archive/audiobook-problem-reports.md)
- ✅ Authentik: accounts with an end date disable themselves (2026-12-22) → [spec](specs/archive/account-expiry.md)
- ✅ Tracker: Home loads again after Floppy 26.11.19 (edge opens only the Home API paths), signed-in canary test `Docker/Authentik/scripts/tracker-browser-test.sh` (2026-12-22)
- ✅ Edge: LAN wake pages of beefy and tower work again under `sniStrict` (TLS options `lan-selfsigned`, check `traefik.lan-wake-pages`, 2026-12-22)
- ✅ Edge: TLS 1.2+ AEAD + `sniStrict`, tunnel verifies Traefik (Origin Server Name per route), wg-chores-demo own network, Cloudflare zone HSTS 12 months + preload (2026-12-22, [spec](specs/archive/edge-tls-tunnel-sni.md))
- ✅ Tech Stack: writing rules (hard facts at a glance, `model` entries compared with Claude incl. cost per 1M tokens), checked by the tests (2026-12-22, [spec](specs/archive/tech-radar-writing-rules.md))
- ✅ CI: every job of `ci.yml` green, first green GitHub run 2026-12-21 ([spec](specs/archive/ci-green.md))
- ✅ Edge: `home.holy-grail.ch` retired, apex → SSO login, public-path checks on `sso` + `wiki` (tunnel), Cloudflare record deleted (2026-12-20, [spec](specs/archive/home-decommission.md))
- ✅ Tech Stack: logo on entry pages, Caddy rewrites `/<any>/logo.svg` to the root, check `radar.item-logo` (2026-12-17, 50e9151b)
- ✅ Notes: features from all repo roadmaps in "Recently changed", broad tags on every page, 2026-12-18 ([spec](specs/archive/notes-recent-features-tags.md))
- ✅ MAM down alert: Telegram once when Prowlarr's MyAnonamouse indexer is down more than 6 h, note when back (2026-12-17, [spec](specs/archive/mam-down-alert.md))
- ✅ Due dates page: one private file (`/var/lib/due-dates`) for all due dates + MAM points, page at due-dates.holy-grail.ch, the whole chain in Rust, MAM-Points merged in (2026-12-10, [spec](specs/archive/due-dates-page.md))
- ✅ Tech Stack: all 81 entries readable (summary, labelled bullets, links to Machines and wiki), shape checked by the build (2026-12-14, [spec](specs/archive/tech-radar-readable.md))
- ✅ MAM points: Rust rewrite + web page to set the balance, `tomigorn` only, LAN/VPN (2026-12-10, [spec](specs/archive/mam-points-web.md))
- ✅ Hardware inventory: public TOML + private serials, notes page, warranty check against due dates (2026-12-04, [spec](specs/archive/hardware-inventory.md))
- ✅ Beefy-Waker: night-job wakes only when files wait: chapters 01:50, PGS 22:10 (installed, off until the PGS run is armed on beefy); count from beefy's `waiting-files`, unknown or stale wakes (2026-12-04, README "Night jobs wake")
- ✅ Friend pages: wait, error, login and ban pages (U6–U10), Tower-Waker 2.2.0 live (2026-12-03, post-update check matches the `v<VERSION>` footer)
- ✅ Wiki: What's new 24–30 Nov, poster status, suggestion lists, burnt-in, fan favourite, My library (2026-11-30, 0d2fde7 c6da5e8)
- ✅ Tower: waker parity with Beefy-Waker, tower sleeps again and wakes in ~2 min (2026-11-30, [spec](specs/archive/tower-waker-parity.md))
- ✅ Alerts: Telegram only for what needs the owner, rest in the 19:00 digest (2026-11-30, [spec](specs/archive/telegram-owner-only.md))
- ✅ SSO: block "unlink account" in every app, Traefik 403 + hidden buttons (2026-11-27, [spec](specs/archive/sso-unlink-block.md))
- ✅ claude-here: browser-reachable session in any allowed folder, auto or batch mode (2026-11-25, [spec](specs/archive/claude-here.md))
- ✅ Wiki: catch-up November 2026 (parts A and B) (2026-11-24, [spec](specs/archive/wiki-catch-up-2026-11.md))
- ✅ Activity: transcode marks with measured limits (4K 5, HDR 4, subtitles 9, audio ≥ 24 at once; monthly re-measure) ([spec](specs/activity-transcode-marks.md)) (2026-12-04)
- ✅ Activity: audiobook request rows (open, failed) via importer `/counts` (2026-11-24)
- ✅ Activity: host boxes in Resources, fastpi NVMe + both HDDs (downloads, library) (2026-11-24)
- ✅ Music: Feishin web UI at music.holy-grail.ch/feishin/, 2026-11-24 → [spec](specs/archive/feishin-web.md)
- ✅ Authentik: login page fits every window size (brand CSS, b062d4c), 2026-11-24 → batch report 2026-11-24
- ✅ Notes wiki: Claude section (reports, handoffs, backlog, roadmaps, open questions), 2026-11-22 ([spec](specs/archive/notes-claude-section.md))
- ✅ Notes: live batch page `claude/now/`, 2026-11-22 ([spec](specs/archive/batch-live-page.md))
- ✅ Notes: own orange theme with PRIVATE NOTES label, stylesheets watched by the build, 2026-11-30
- ✅ Notes: Telegram alert when a site build fails, one per failure streak, 2026-11-30
