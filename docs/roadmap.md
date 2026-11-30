# Roadmap (fastpi)

| Feature | Status |
|---|---|
| Update automation: OS packages, tower updater, rebuild list ([spec](specs/update-automation.md)) | 🔨 built and verified 2026-11-30; next: bump tool for tags, digests, base images, lockfiles (Open questions) |
| Navidrome PoC on fastpi with Authentik SSO incl. phone apps ([spec](specs/navidrome-poc.md)) | 🔨 live; Feishin done 2026-11-24; next: phone-app choice (Open questions), then the real library |

## Open questions

- Music on phones: no app logs in with the Holy Grail alone except Jellyfin Quick Connect apps (Finamp, Manet). Options: ⭐ test Finamp + Quick Connect against Navidrome on fastpi (needs a `/jellyfin` route without forward-auth; experimental API); Jellyfin on beefy with Finamp (mature, ~45 s wake); Plexamp (plex.tv account per user, Pass for downloads). Also: what about Feishin disappointed? Research: notes `music-server-navidrome-alternatives.md`, section "Apps and one product for everything".
- Music: removing someone from `music-users` does not end an open session (up to 24 h, `access_token_validity` on `music-proxy`). Shorten it to 1 h (⭐, re-login is silent while the Holy Grail session lives) or keep 24 h? Report: notes reports/2026-11-24.md
- Navidrome PoC: where does the real music library come from (computer, tower, beefy?) and how big is it (disk space, track count)? Decides when and how it gets copied to `/mnt/seagate-black/library/music`. Details: [specs/navidrome-poc.md](specs/navidrome-poc.md)
- Update automation, bump tool for pinned tags, digest pins, base images and lockfiles (decides what gets built next, [spec](specs/update-automation.md)): ⭐ extend our `auto_update.py` plus `cargo update`, `uv lock --upgrade`, `npm update` with a release-age wait in the weekly rebuild slot (reuses cool-down, check, rollback; bash/Rust, no new service) · Updatecli (standard tool, but no cool-down or rollback, needs our own wrapper). Renovate was ruled out.
- Update automation, Docker engine (29.10.1 waits): update automatically in the night window with check + rollback on beefy only ⭐ (fastpi stays by hand: an engine restart restarts the edge) · keep both by hand. Beefy's side: beefy roadmap.
- Tower waker, a desktop sync client checks every 30 s and keeps tower awake: ⭐ watch `tower_idle_busy` for 1-2 weeks first · count only real transfers now ([spec](specs/archive/tower-waker-parity.md)).
- Tower waker, weekly maintenance wake: ⭐ no, wake by hand when `TowerFlashBackupStale` fires · weekly 03:55 wake (~30-40 min at ~25 W of electricity).

## By hand

- ✋ SSO unlink block, item 2: sign in to Jellyfin once with Holy Grail in the browser and once with Quick Connect (TV or phone), both must still work. Why: the Traefik 403 rules sit next to the login routes ([spec](specs/archive/sso-unlink-block.md)).
- ✋ Telegram alert links: tap the "Details" link in one real Telegram alert (behind SSO); the verifier could not open Grafana ([spec](specs/archive/telegram-owner-only.md)).
- ✋ Docker engine 29.10.1 waits on fastpi and beefy; on fastpi afterwards restart the containers that use the Docker socket (attended, restarts the edge) ([spec](specs/update-automation.md)).
- ✋ Optional: drop the now unused allow entry `Bash(python3 /home/pi/reports/_web/mkreport.py *)` from `~/Projects/.claude/settings.json` (permissions are your call).

## Done
- ✅ Wiki: What's new 24–30 Nov, poster status, suggestion lists, burnt-in, fan favourite, My library (2026-11-30, 0d2fde7 c6da5e8)
- ✅ Tower: waker parity with Beefy-Waker, tower sleeps again and wakes in ~2 min (2026-11-30, [spec](specs/archive/tower-waker-parity.md))
- ✅ Alerts: Telegram only for what needs the owner, rest in the 19:00 digest (2026-11-30, [spec](specs/archive/telegram-owner-only.md))
- ✅ SSO: block "unlink account" in every app, Traefik 403 + hidden buttons (2026-11-27, [spec](specs/archive/sso-unlink-block.md))
- ✅ claude-here: browser-reachable session in any allowed folder, auto or batch mode (2026-11-25, [spec](specs/archive/claude-here.md))
- ✅ Wiki: catch-up November 2026 (parts A and B) (2026-11-24, [spec](specs/archive/wiki-catch-up-2026-11.md))
- ✅ Activity: audiobook request rows (open, failed) via importer `/counts` (2026-11-24)
- ✅ Activity: host boxes in Resources, fastpi NVMe + both HDDs (downloads, library) (2026-11-24)
- ✅ Music: Feishin web UI at music.holy-grail.ch/feishin/, 2026-11-24 → [spec](specs/archive/feishin-web.md)
- ✅ Authentik: login page fits every window size (brand CSS, b062d4c), 2026-11-24 → batch report 2026-11-24
- ✅ Notes wiki: Claude section (reports, handoffs, backlog, roadmaps, open questions), 2026-11-22 ([spec](specs/archive/notes-claude-section.md))
- ✅ Notes: live batch page `claude/now/`, 2026-11-22 ([spec](specs/archive/batch-live-page.md))
