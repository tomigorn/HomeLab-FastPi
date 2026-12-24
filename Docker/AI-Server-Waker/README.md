# AI-Server-Waker

Wakes **ai-server** (`192.168.1.196`, local LLM box, repo HomeLab-AI-Server) when a signed-in user opens `https://ai.holy-grail.ch`, so ai-server can power itself off after 30 min idle. Runs on fastpi, host network **`:9003`**. A copy of [Tower-Waker](../Tower-Waker/README.md) v2 (Rust, `scratch` image, uid 65070); read [Beefy-Waker](../Beefy-Waker/README.md) for the gate idea. Spec: [ai-server-waker](../../docs/specs/ai-server-waker.md).

| Path | What |
|---|---|
| `rust/` | `src/main.rs` routes, stages, wake campaign, plug power-cycle; `alert.rs` Alertmanager POST + `ai_wake.prom`; `web.rs`, `wol.rs` identical copies of Tower-Waker's; `client.rs` copy of Beefy-Waker's |
| `tests/blackbox/` | 43 black-box tests (fakes for ai-server ssh/Open WebUI/llama router behind TLS with a required client cert, WoL, Alertmanager, Home Assistant; network-less `ctest.sh`; `run.sh` makes a throwaway test CA): `tests/blackbox/run.sh` |
| `scripts/ai-server-maintenance.*` | weekly maintenance wake (service, timer, script), see Weekly maintenance; test `bash tests/test-ai-server-maintenance.sh` |
| `scripts/ai-idle-pull.*` | user timer: ai-server's idle verdict and health file (`ai_health_*`: Open WebUI, queue, mounts, ECC) into Prometheus; test `bash tests/test-idle-pull.sh` |
| `secrets/llama-api-key` | copy of HomeLab-AI-Server `Docker/Llama-Cpp/secrets/api-keys`, owner 65070, mode 400 (gitignored) |
| `secrets/ai-power-token` | token for HA's `POST /power` push, copy of `ai_power_push_token` in HA `secrets.yaml`, owner 65070, mode 400 (gitignored) |
| `secrets/waker.crt`, `waker.key`, `ai-ca.crt` | client certificate CN=waker + our CA for ai-server's TLS proxy (HomeLab-AI-Server README "Backend TLS"), owner 65070; probes go to `:3443` (`/health`) and `:8443` (`/v1/models`) over TLS 1.3 only, `AI_TLS_*` in `.env`; missing or bad certs = no start |
| `../Traefik/traefik/dynamic/ai-wake.yml` | middleware `ai-wake` (forwardAuth `/gate`) |
| `../Home-Assistant/config/packages/ai_wake.yaml` | plug power-cycle on a local-only webhook |

## How ai-server sleeps and wakes

| Part | What |
|---|---|
| Idle → power off | `ai-idle` timer on ai-server, every minute, **30 min** idle (HomeLab-AI-Server `scripts/idle-watcher/`) |
| Busy signals | llama request in flight or tokens since the last check, an open chat tab (ai-status `/activity`), interactive SSH and ssh commands open ≥ 10 s, any container outside `BASE_CONTAINERS`, `/etc/ai-keep-awake` (ignored when older than 12 h), a failed probe |
| Pause auto-off | `sudo touch /etc/ai-keep-awake` on ai-server (survives reboots), release with `sudo rm` |
| In Prometheus | `ai-idle-pull` every 5 min → `ai_idle_busy{reason}`, `ai_idle_last_busy_timestamp_seconds{reason}` (idle graph ends at 25–29 min = powered off), `AiServerAwakeLong` (6 h up, daily digest), `ai_health_*` and its alerts (grafana README "AI stats") |
| Wake | signed-in page load → WoL every 20 s until ssh answers |
| No ssh after 180 s | plug power-cycle through Home Assistant (`switch.ai_socket` off 60 s, on; BIOS powers on after AC), at most once per 6 h, **only if the plug reads <= 20 W (standby ~7 W) in a reading not older than 3 min**; above 20 W (box on, booting) or no fresh reading: no cut, log `box is on (<W> W), no power cut` / `no fresh power reading, no power cut`, the wake fails as `box_on` / `no_power_reading` |
| Not ready after 480 s | "AI chat did not start" page + **Try again**, `AiServerWakeFailed` 🆘 (route `telegram-power`, once per 6 h); `AiServerWakeRecovered` ✅ when ready again |
| `ssh ai-server` | wakes it (WoL in `~/.ssh/config`); `ssh ai-server-direct` never does |
| By hand, LAN/VPN | page `https://ai-server-wol.fastpi.homelab/` (Traefik `ai-server-wol.yml`); from a script `curl -fsSk -X POST -H X-Wake:1 https://ai-server-wol.fastpi.homelab/wake` (without the header 403) |

## Weekly maintenance (2026-12-17)

ai-server updates itself weekly (HomeLab-AI-Server `scripts/ai-update`, root timer **Sat 03:45**: image digests with rollback, OS packages, reboot only when required and checks pass). `ai-server-maintenance.timer` (fastpi user timer, **Sat 03:30**, no catch-up) wakes it for that run and reads the result. Spec: HomeLab-AI-Server `docs/specs/same-setup-as-fastpi.md`.

| Step | What |
|---|---|
| Wake | asleep: `POST :9003/wake` (`X-Wake: 1`), waits up to 10 min for `ssh ai-server-ops` |
| Wait | polls `sudo ai-ops update-status` every minute until the run of today reports (after an update reboot: until its boot check reports); cap 2 h 30 |
| Metrics | `ai_server_maintenance_*` (`last_result`, `last_success_timestamp_seconds`, `step_ok{step=wake,images,os,reboot,healthy}`), `ai_server_update_images{result}`, `ai_server_update_pending{kind,item,have,want}` in `/var/lib/node-exporter/textfile/ai_server_maintenance.prom` |
| Alerts | `grafana/prometheus/rules/ai-server-maintenance.yml`: `AiServerUpdateFailed` (a step failed, incl. a rollback or unhealthy after the reboot), `AiServerMaintenanceStale` (8 days), `AiServerMaintenanceNeverRan`: critical, Telegram + email; `AiServerWeeklyUpdate`: digest message with the one-way updates to do by hand |
| End | ai-server powers itself off after 30 min idle (ai-idle) |

```
scripts/ai-server-maintenance.sh --dry-run        # only looks: up?, last result; never wakes
systemctl --user start ai-server-maintenance.service   # run it now (wakes ai-server if asleep, waits for an ai-update run)
cp scripts/ai-server-maintenance.{service,timer} ~/.config/systemd/user/ && systemctl --user daemon-reload && systemctl --user enable --now ai-server-maintenance.timer
```

## Gate (`/gate`, forwardAuth after `authentik@file`)

| Request | Answer |
|---|---|
| a wake is running | 503 wait page (refresh 5 s) |
| Open WebUI `/health` = 200 (cached 5 s) | 200, pass through |
| asleep, not signed in (`X-Authentik-Username` from Traefik `172.24.255.3`) or not a page load (`Sec-Fetch-Mode: navigate`, else `Accept: text/html`) | 503 "asleep", **no wake** (an open tab's polling never wakes it) |
| asleep, last wake failed | "did not start" page; **Try again** (`/?ai-wake-retry=1`) starts a new wake |
| asleep, signed-in page load | wake + 503 wait page |

Wait page: count-up timer, "Usually ready after about 4 min" (`WAKE_COUNTDOWN`), stages **Power on** (during a plug cycle: "Restarting the power") → **Server reachable** (ssh) → **Chat app** (Open WebUI `/health`) → **Model loaded** (llama router `/v1/models`, any model `loaded`; without a key file only Open WebUI counts). Ready = Open WebUI healthy and a model loaded; the next refresh opens the chat.

| Endpoint | What |
|---|---|
| `GET /` | LAN page: stages, Start button (polls `/status`) |
| `GET /status` | `{"up", "phase": idle\|waking\|power_cycle\|broken, "stage": {"ssh", "webui", "model"}, "waited_seconds", "power_cycled"}` |
| `POST /wake` | header `X-Wake: 1`, a browser `Origin` must be this host (CSRF guard) |
| `GET /healthz` | `ok` |
| `POST /power?w=<watts>` | Home Assistant's push of `sensor.ai_power` (on change + every minute, `packages/ai_wake.yaml`); header `X-Power-Token` = the token file, only from `POWER_PUSH_FROM`; 403 otherwise, 400 for a bad value |

Metrics `/var/lib/node-exporter/textfile/ai_wake.prom`: `ai_wake_phase{phase}`, `ai_wake_campaigns_total`, `ai_wake_power_cycles_total`, `ai_wake_failures_total{reason=no_boot|service_down|model_not_loaded|box_on|no_power_reading}`, `ai_wake_recoveries_total`, `ai_wake_last_event_timestamp_seconds{event}`.

## Config (`.env`)

Commented in `.env.example`. Secret: `HA_WEBHOOK_ID` (= `ai_wake_cycle_webhook` in Home Assistant `secrets.yaml`). Power guard: `secrets/ai-power-token` (= `ai_power_push_token` in HA `secrets.yaml`, owner 65070, mode 400), `POWER_PUSH_FROM`, `POWER_CUT_MAX_W=20`, `POWER_FRESH=180`; no token = no readings = no cut. Times from the measurements (WoL to ssh ~126 s, to healthy containers ~150 s, cold model load ~60–80 s): `PLUG_CYCLE_AFTER=180`, `WAKE_GIVEUP=480`, `WAKE_COUNTDOWN=240`.

## Operations

```sh
# fastpi, ~/Projects/Docker/AI-Server-Waker:
flock ~/.cache/claude-work/rust-build.lock ../_global/scripts/update-project.sh . build   # build (cargo test inside) + deploy
tests/blackbox/run.sh                                                                     # black-box suite on the built image
curl -s http://192.168.1.2:9003/status                                                    # never wakes ai-server
docker logs ai-server-waker | grep -E 'sent WoL|stage:|power-cycle|wake failed'
```

- The llama key is never logged; after a key change: `sudo install -o 65070 -g 65070 -m 400 ~/HomeLab-AI-Server/Docker/Llama-Cpp/secrets/api-keys secrets/llama-api-key`.
- Out-of-band wake: `wakeonlan -i 192.168.1.255 0c:c4:7a:97:a0:e3`; after a power cut only the plug helps (Home Assistant, `switch.ai_socket` off ≥ 60 s, on).
- Traefik reaches the gate because `9003` is in `TRAEFIK_BACKENDS` of `_global/scripts/host-input-guard.sh`; `ai-wake` sits after `authentik@file` in `dynamic/ai.yml` and `ai-direct.yml` (live since 2026-12-14). The idle off on ai-server is not armed yet (`DRY_RUN=1`).
