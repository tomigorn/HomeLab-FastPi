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
