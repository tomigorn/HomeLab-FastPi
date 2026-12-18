# AI-Server-Waker

## Goal
ai-server (local LLM box, repo HomeLab-AI-Server) powers itself off after 30 min idle and comes back when someone opens `https://ai.holy-grail.ch`: a wait page like Beefy-/Tower-Waker shows the boot stages and opens the chat when the model is ready. Copy of the proven Tower-Waker v2 (Rust, scratch image, host network on fastpi), port `:9003`.

## Done-list
| # | Item | Verified by | Status 2026-12-14 |
|---|---|---|---|
| 1 | `Docker/AI-Server-Waker` on fastpi `:9003`, Rust like Tower-Waker (`/gate`, `/`, `/status`, `POST /wake`, `/healthz`), pinned image, fixed setup per the Docker template | black-box tests, `curl` | ✅ v1.0.0 live, 25 unit + 27 black-box tests |
| 2 | Traefik `ai` router: `authentik@file` first, then the wake gate, so only logged-in `ai-users` can wake it (no scanner wakes) | logged-out request does not wake; verifier | ✅ 2026-12-14 (owner yes): `9003` in `TRAEFIK_BACKENDS`, `ai-wake` after `authentik@file` in `ai.yml` and `ai-direct.yml` (commit `20aab92d`); the page-load-only and signed-in-only rules are in the gate's tests |
| 3 | Wait page: stages power on → reachable (ssh) → Open WebUI healthy → model loaded (llama router `/v1/models` status), elapsed time, polls every 5 s, redirects to the chat when ready | verifier screenshots | 🔨 built and tested with fakes; screenshots with the first real cold wake |
| 4 | Wake: WoL first; no ssh after 180 s → power-cycle fallback through Home Assistant (`switch.ai_socket` off 60 s → on; BIOS powers on after AC) via a local-only HA webhook; nothing after 480 s → error page + alert (Alertmanager, like Tower) | test with fakes; one real cold wake | 🔨 fakes pass, HA automation loaded (never fired); real cold wake pending |
| 5 | Idle watcher on ai-server (systemd timer): powers off after 30 min without activity. Busy: llama request in flight or within 30 min, Open WebUI sessions/requests, SSH sessions, benchmark/sandbox containers running, keep-awake file `/etc/ai-keep-awake` (survives reboots) | unit test of the verdict; dry-run log | 🔨 `ai-idle` timer live in dry-run (`DRY_RUN=1`), keep-awake set for the benchmarks |
| 6 | Idle verdict into Prometheus like `tower-idle-pull` (`ai_idle_busy{reason}`), alert `AiServerAwakeLong` | metric visible | ✅ metric in Prometheus, rule loaded, promtool test |
| 7 | README (fastpi Docker/AI-Server-Waker), roadmap, host file, friends' wiki (ai chat may take ~4 min to start) | review | 🔨 READMEs and roadmaps done, wiki AI guide says "coming soon: about 4 minutes"; host file and wiki update at go-live |

## Go-live (in this order)
1. ✅ 2026-12-14: `9003` in `TRAEFIK_BACKENDS` of `Docker/_global/scripts/host-input-guard.sh`.
2. ✅ 2026-12-14: `ai-wake` after `authentik@file` in `ai.yml` and `ai-direct.yml`.
3. After the benchmarks: `sudo rm /etc/ai-keep-awake`, `DRY_RUN=0` in `/etc/ai-idle.conf` on ai-server, one real cold wake (WoL) and one plug-cycle wake.
4. Host file line "No idle auto-off yet" updated; wiki (`ai-users` only): "Coming soon" notes in `ai/index.md` and `ai/help.md` become current, What's new entry.

## Untouched
- No Traefik/Authentik/CrowdSec restart: dynamic file only, `docker logs traefik` clean after.
- The API (`https://ai-api.holy-grail.ch/v1`, LAN + VPN) has no gate: coding clients wake ai-server with the wake page or `ssh ai-server` (WoL).

## Decisions (2026-12-14)
- Timers from measurements: WoL to ssh ~126 s, reboot to healthy containers 153 s, plus a cold model load ~60–80 s → ~3.5–4 min to the first answer. Page polls 5 s; plug fallback at 180 s; give up at 480 s.
- Idle 30 min (agreed 2026-12-13). The watcher is installed with `/etc/ai-keep-awake` present until the benchmark chains are done.
- Rust, mirroring Tower-Waker (fastpi rule: self-written code is Rust); port 9003.
- Gate wakes only on a signed-in page load from Traefik (`Sec-Fetch-Mode: navigate`): an open chat tab's polling after an idle power-off must not wake it again. Pass-through needs only Open WebUI healthy; the model stage counts only during a wake (2026-12-14).
- The HA automation does the 60 s cut itself (the waker only POSTs once): a waker restart cannot leave the plug off; an HA restart inside the cut switches it back on (2026-12-14).
- Idle watcher: Rust binary built on fastpi for x86_64 (static, musl), in HomeLab-AI-Server `scripts/idle-watcher/`; installed in dry-run until the cold-wake test (2026-12-14).
- Waker uid 65070 (65007 was taken by Stonks) (2026-12-14).

## Decisions (owner 2026-12-18, "fix it", checked on the 12-17/18 data)
- The idle off works (6 power-offs at 30 min); the "reset at ~26 min" in Prometheus is the 5-min pull: the series ends when ai-server is off. New `ai_idle_last_busy_timestamp_seconds{reason}` shows what reset it between pulls.
- No automated wake found: wakes were signed-in page loads, Claude sessions (`ssh ai-server` WoL) and manual canary tests; boot checks and blackbox probes never reach the gate signed in.
- ssh commands open ≥ 10 s (deploys, builds) count as busy (one deploy was powered off mid-build on 12-17 17:54); interactive logins as before; monitoring pulls stay below 10 s.
- `/etc/ai-keep-awake` older than 12 h is ignored (log line, `ai_idle_keep_awake_stale 1`), not deleted.
- Power guard (owner 2026-12-18): on 12-17 ~20:30 the plug cut could hit a box that was on and still booting (hard power-off, filesystem/LUKS risk). The waker now cuts only with a plug reading <= 20 W (standby ~7 W) that is <= 3 min old; above 20 W it logs `box is on (<W> W), no power cut`, with no/stale reading `no fresh power reading, no power cut`, and the wake fails with reason `box_on` / `no_power_reading` (fail closed).
- Readings: HA has no long-lived token by design, so HA pushes `sensor.ai_power` to `POST /power` on the waker (on change + every minute, `packages/ai_wake.yaml`), header token `ai_power_push_token` = `secrets/ai-power-token`, accepted only from `POWER_PUSH_FROM` (fastpi's LAN address, HA is host network).
- Failed wakes 12-17 20:27 and 20:40: the LAN cable was on `eno1` (carrier there, none on `eno2` until 20:48:30), not a timeout; WoL to ssh 100–126 s and model loaded ~195 s fit `PLUG_CYCLE_AFTER=180` / `WAKE_GIVEUP=480`, unchanged.
