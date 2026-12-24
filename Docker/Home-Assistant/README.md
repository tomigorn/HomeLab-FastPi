# Home Assistant

[Home Assistant](https://www.home-assistant.io/) home-automation platform, run
on **fastpi** (`192.168.1.2`) as a single Docker Compose service. Current use
case: **electricity monitoring + on/off control** of smart plugs (the
"Grafana/Prometheus, but interactive" goal).

Runs the official **`ghcr.io/home-assistant/home-assistant:stable`** image
(Container install — no Supervisor / no add-ons; anything that would be an
"add-on" becomes its own container here, e.g. a future Zigbee2MQTT + Mosquitto).

## Deployment

```bash
cd /home/pi/Projects/Docker/Home-Assistant
docker compose up -d
docker compose logs -f          # watch boot; Ctrl+C stops the view, not HA
```

- **`network_mode: host`** — HA needs the host network for LAN device discovery
  (mDNS/SSDP) and to reach smart plugs directly. With host mode HA serves on the
  host at **`http://192.168.1.2:8123`** (the `ports:` key is ignored).
- Config is a **bind mount** (`./config`) so it is easy to inspect/back up/commit.
- `mem_limit: 1g`, `TZ` from `.env` (Europe/Zurich).

### Accessing the UI

| URL | Works? | Notes |
|---|---|---|
| `http://192.168.1.2:8123` | ✅ always | Plain HTTP on the IP — the reliable address. |
| `http://fastpi.homelab:8123` | ✅ on LAN | Resolves via AdGuard. May need an explicit `http://`. |
| `https://…:8123` | ❌ | HA serves **plain HTTP** here, no TLS. Don't use `https`. |
| `https://ha.holy-grail.ch` | ✅ LAN + VPN | Via Traefik, Authentik login — see [Authentik SSO](#authentik-sso). |

> **Browser gotcha:** modern browsers auto-upgrade typed hostnames to `https://`
> ("Always use secure connections" / HSTS from other `*.holy-grail.ch` sites).
> Since HA has no TLS on `:8123`, the upgraded request fails. Use the **IP**, an
> **incognito** window, or disable the browser's HTTPS-upgrade for the hostname.
> For a proper `https://` name use **`https://ha.holy-grail.ch`** (Traefik).

### Onboarding (one-time, manual — NOT in git)

There is no YAML for "create my login". On first run, open the UI and:

1. Create the **admin account** (username + strong password).
2. Set location / **Metric** units / currency **CHF** (CHF matters for Energy
   dashboard cost calc).
3. Enable **2FA**: *username (bottom-left) → Multi-factor Authentication → TOTP*.

Credentials live in `config/.storage/auth` (users + tokens) — this is
**gitignored** and must never be committed.

> **Fresh install note (since 2026-10-18):** onboarding needs the password provider,
> so on a brand-new `.storage` comment out `auth_providers: []` in
> `configuration.yaml` first, onboard, sign in once with Holy Grail, make that OIDC
> user the owner, delete the local account and put `[]` back — see
> [Authentik SSO](#authentik-sso).

## Authentik SSO

Since 2026-10-18, **`https://ha.holy-grail.ch`** (LAN + VPN only) logs in through
Authentik with the custom component
[hass-oidc-auth](https://github.com/christiaangoossens/hass-oidc-auth) (MIT) — HA's
own login, not Traefik forward auth (that would break the Companion apps and the API).

| Piece | Where |
|---|---|
| Authentik provider/app `home-assistant` (PUBLIC client + PKCE, strict redirect `https://ha.holy-grail.ch/auth/oidc/callback`, bound to `homelab-admins`) | `Docker/Authentik/scripts/provision-admin-sso.py` section 6 |
| Client id (not secret) | `.env` `HA_OIDC_CLIENT_ID` (written by the provisioning pipe) → `docker-compose.yaml` env → `client_id: !env_var HA_OIDC_CLIENT_ID` |
| `auth_oidc:` block | `config/configuration.yaml` |
| Component code | `config/custom_components/auth_oidc/` (committed, pinned) |
| Traefik route | `Docker/Traefik/traefik/dynamic/home-assistant.yml` (`local-networks@file`) |
| Reverse-proxy trust | `config/.storage/http` — see below |

**Who gets in, as what.** Members of the Authentik group `homelab-admins` become HA
**administrators** (`roles.admin`), members of `homelab-users` normal users (`roles.user`, the everyday account `jane`; admin split 2026-10-27). The groups claim comes with the `profile` scope — Authentik has
no `groups` scope, so `features.include_groups_scope: false`. **Roles are applied at
first login only**: removing someone from the group later does not demote or lock
out their HA user — do that in HA (*Settings → People → Users*) and revoke their
refresh tokens. A first login creates a new HA user + person
(`automatic_person_creation`).

**SSO-only — there is no local login (since 2026-10-18).** `configuration.yaml` sets
`homeassistant: auth_providers: []`, which disables HA's username/password provider
(omitting the key would bring it back: HA's default is `[{type: homeassistant}]`).
`auth_oidc` registers itself as the only provider, so `/auth/providers` lists just
`auth_oidc`, a `login_flow` with handler `homeassistant` is refused, and
`?skip_oidc_redirect=true` no longer offers a password form. The smoke test checks this
("home assistant sso-only").

- **Owner = the OIDC user** "Jane (admin)" (`jane-admin`, `system-admin`) since the admin split 2026-10-27; "Jane" (everyday, Companion app, device trackers) is `system-users`. Backup before the move: `config/.storage/auth.bak-admin-split`. Person pictures = the picker URL of each account's avatar (`.storage/person` `picture`); hass-oidc-auth ignores the `picture` claim, so a new pick does not reach HA by itself.
- Before 2026-10-27 the owner was the OIDC user "Jane" (created at the first SSO login, `system-admin`).
  The old local owner `admin` was deleted (user, credential, password entry, refresh
  tokens, frontend prefs). Its person `person.admin` was kept, unlinked (no user), so
  its entity and history stay; it never had device trackers. Long-term statistics,
  states, the Energy dashboard (`.storage/energy`) and the Electricity dashboard
  (`ui-lovelace.yaml`) are global — not tied to any user — and were verified unchanged.
- **No long-lived access tokens exist**; InfluxDB/Grafana get HA data by HA *pushing*
  to InfluxDB (config entry), so no consumer depends on a user.
- `automatic_user_linking` stays **off**.
- **Backup taken before the switch** (HA stopped, whole `config/` incl. `.storage`,
  `home-assistant_v2.db`, `zigbee.db`, plus compose + `.env`):
  `/home/pi/backups/home-assistant/ha-config-2026-10-18-pre-sso-only.tgz` (mode 600).

SSO only works on `https://ha.holy-grail.ch`: Authentik accepts only that callback URL,
so a browser on `http://192.168.1.2:8123` ends on an Authentik "redirect URI" error.
Use `https://ha.holy-grail.ch` (LAN + VPN).

**Shell recovery (Authentik down, or `auth_oidc` fails to load).** Without a working
`auth_oidc` HA has *zero* login methods, so recover from fastpi's shell:

```bash
cd /home/pi/Projects/Docker/Home-Assistant
# 1. create a local password credential (safe while HA runs: with auth_providers: []
#    nothing else writes that store)
docker exec -it homeassistant hass --script auth -c /config add recovery '<password>'
# 2. re-enable the password provider: in config/configuration.yaml replace
#      auth_providers: []
#    with
#      auth_providers:
#        - type: homeassistant
sudo nano config/configuration.yaml
docker compose restart
# 3. log in at http://192.168.1.2:8123/?skip_oidc_redirect=true as "recovery"
#    (the first login creates an admin user)
# 4. undo: delete the "recovery" user in Settings > People > Users,
#    put auth_providers: [] back, docker compose restart
```

Last resort: restore the backup above (`docker compose stop`, extract over `config/`,
`docker compose start`) — that brings back the old `admin` owner and its password.

**Companion apps** log in via the OIDC option (a **device code** entered in a browser at `https://ha.holy-grail.ch/auth/oidc/device`, since 1.4.0).
That only works with the app's server URL **`https://ha.holy-grail.ch`** (LAN/VPN
only), for the same callback reason. Username/password login in the app is gone.

**Reverse-proxy trust lives in `.storage/http`, not YAML.** Since HA 2026.10 the
`http:` integration is configured in the UI (*Settings → System → Network*) and stored
in `.storage/http`; an `http:` block in `configuration.yaml` is **ignored** (only a
repair issue appears) once the one-time YAML migration has run. The stored `stable`
config holds `use_x_forwarded_for: true` and `trusted_proxies: [172.24.0.0/16]`
(the `traefik_proxy` bridge — Traefik connects from its container IP, `172.24.255.3`
today, which is not pinned). Without it every request via Traefik gets **400**
("request from a reverse proxy … not set-up for reverse proxies"); direct `:8123`
requests are unaffected. If `.storage` is ever lost, set it again in the UI, or with
HA **stopped** add those two keys to `data.stable` in `.storage/http`.

**Installing / updating the component.** It is not from HACS; the release zip is
vendored in git (`custom_components/auth_oidc/`, plus the upstream `LICENSE.md`).
To update (check the release notes and the minimum HA version first):

```bash
V=1.4.0   # new version
D=$(mktemp -d); X=$(mktemp -d)
curl -sSfL -o $D/z.zip https://github.com/christiaangoossens/hass-oidc-auth/releases/download/v$V/hass-oidc-auth.zip
sha256sum $D/z.zip   # must equal the asset digest:
gh api repos/christiaangoossens/hass-oidc-auth/releases/tags/v$V --jq '.assets[] | {name,digest}'
(cd $X && unzip -q $D/z.zip) && grep '"version"' $X/manifest.json
sudo rsync -a --delete --exclude LICENSE.md $X/ config/custom_components/auth_oidc/
docker compose restart
```

1.4.0 = sha256 `b0d27b8128ccc9bdca9f0962fd5fa44c5c790c34fa6c01851b73a8ac4b43a0fb` (installed 2026-12-24 from 1.2.1; needs HA ≥ 2025.11; its `joserfc`/`aiofiles` requirements are already in the HA image). Since 1.4.0 the desktop login goes straight into HA (no "Continue on this device" page), and `/auth/providers` lists `auth_oidc` only once a login has started (empty otherwise; the smoke test accepts empty or `auth_oidc`, never `homeassistant`). Check after an update: `live-check login` (real canary SSO login, FAIL on a finalize page). The `auth_oidc` schema **silently drops unknown keys** — check option
names against the component's `docs/configuration.md` and confirm with
`docker exec -e HA_OIDC_CLIENT_ID=x homeassistant python -m homeassistant --script check_config -c /config --info auth_oidc`.

## Config-as-code

HA is a **hybrid**: human-authored YAML is committed; the machine-managed
runtime store (`.storage/`), the database, logs, and secrets are not.

**Committed** (`config/`):
- `configuration.yaml` — loads `default_config`, enables `packages/`, themes,
  the `automations`/`scripts`/`scenes` includes, and the dashboard registration
  (see [Dashboards](#dashboards)).
- `ui-lovelace.yaml` — the default **Overview** dashboard, config-as-code
  (see [Dashboards](#dashboards)).
- `packages/*.yaml` — one file per feature (see [Smart plugs](#smart-plugs-mystrom)).
- `automations.yaml`, `scripts.yaml`, `scenes.yaml` — the UI editors write here.
- `secrets.yaml.example` — template; copy to `secrets.yaml` and fill real values.

**Ignored** (see `.gitignore`): `secrets.yaml`, `*.db*`, `*.log*`, `.storage/`
(auth tokens, device/entity registries, **integration config entries**),
`.cloud/`, `tts/`, `deps/`, `backups/`.

> Integrations/devices added via the **UI** (config flow) land in `.storage` and
> are **not** committable. To keep a device in git, define it in YAML instead
> (the myStrom plug below does exactly this).

### Editing workflow

HA runs as **root**, so `config/*` files are root-owned — edit with `sudo`.

```bash
sudo nano config/packages/plug_fastpi.yaml
# validate before applying:
docker exec homeassistant python -m homeassistant --script check_config -c /config
# apply: reload the domain in Developer Tools → YAML (REST/Template/Automations),
# or restart for core/package changes:
docker compose restart
```

## Dashboards

Our config-as-code dashboard is `config/ui-lovelace.yaml`, registered in
`configuration.yaml` under `lovelace.dashboards`:

```yaml
lovelace:
  dashboards:
    lovelace:
      mode: yaml
      filename: ui-lovelace.yaml
      title: Electricity
      icon: mdi:power-plug
      show_in_sidebar: true
```

In the sidebar it shows as **Electricity** 🔌, with five views (the fifth, **AI-Server**, is separate from the totals, see [AI-Server plug](#ai-server-plug-tuya-not-mystrom)):
- **Overview** 🔌 — a `panel`-mode two-row grid (`vertical-stack` of
  `horizontal-stack`s, so each row spans full width instead of being scattered
  by masonry): **row 1** = total-power gauge · *Total — measured* (all plugs) ·
  *Total — incl. vampire*; **row 2** = FastPi · Beefy · Tower · **Vampire draw** cards;
  then the 24 h power history (per plug + total). See
  [Vampire draw](#vampire-draw-standby--parasitic-loads).
- **Measured** 📟 (`mdi:gauge`, path `/measured`) — live snapshot, tariff &
  price, projected yearly cost, per-period kWh + cost tables, and long-term
  day/month/power graphs. (Renamed from "Energy" to avoid clashing with HA's
  native Energy dashboard.) Two controls sit directly under **Live**:
  - a **timeframe dropdown** (`input_select.measured_timeframe`: Today / This
    week / This month / This year / Lifetime) — the kWh + CHF tables show **only
    the selected period** (via one `conditional` card per timeframe), instead of
    one giant always-on table of every period.
  - a **Show-vampire toggle** (`input_boolean.measured_show_vampire`) — adds a
    **Vampire** row and a **Total incl. vampire** row to those tables and to the
    projected-yearly-cost card (via `conditional` entity rows). Off by default;
    the graphs stay plugs-only.

    Both helpers live in `config/packages/measured_controls.yaml`. Lifetime shows
    all measured data since 3 Jul 2026 — energy and cost (see below).
- **Uptime** 🖥️ (`mdi:server`, path `/uptime`) — is each server up right now, and
  for how long has it been so. A server counts as **up when its plug pulls
  > 3 W**; at or below that it is shut off, sleeping or hibernating (only the
  sub-watt standby / WOL-NIC trickle). Per host it shows the current Up/Down
  state (with time-in-state via `secondary_info: last-changed`), live power
  draw, and uptime totals for **today** (h + %), the **last 24 h** (h) and the
  **last 7 days** (%); plus two 7-day uptime-% gauges and a 7-day Up/Down
  timeline graph. All entities live in `config/packages/uptime.yaml` (see
  [Server uptime](#server-uptime)). The 24 h / 7-day figures fill in from the
  recorded on/off history, so they start near zero right after the tab is added.
- **Calculator** 🧮 (`mdi:calculator`, path `/calculator`) — what-if: type a
  wattage into `input_number.calculator_watts` (`config/packages/cost_calculator.yaml`)
  and a markdown card shows the cost of running it **24/7 for a year** at the
  current EWZ prices (`sensor.electricity_price_high` / `_low`): CHF/year, /month,
  /day, kWh/year, high/low split and blended CHF/kWh. A 24/7 week is 96 h high
  (Mon–Sat 06–22) + 72 h low → 57.1 % / 42.9 %; year = 8760 h; holidays ignored.
  All maths lives in the card's Jinja template — no sensors, so nothing reaches
  InfluxDB/Grafana or long-term stats. Shows a warning if the year's prices are missing.

Editing the YAML content only needs a **browser refresh**; changing the
registration (title/icon/mode) needs `docker compose restart`.

### Grundriss (own dashboard)

Sidebar entry **Grundriss** 🗺️ (`mdi:floor-plan`), address `/wohnung-grundriss` (HA needs a hyphen in a dashboard address), file `config/ui-grundriss.yaml`, registered next to Electricity in `configuration.yaml` (`lovelace.dashboards.wohnung-grundriss`; a registration change needs an HA restart). The flat as a floor plan with live values, a built-in `picture-elements` card (spec `docs/specs/archive/ha-floorplan.md`). Start page instead of Overview: avatar → Dashboard → Grundriss (per user).

- Images: `config/www/grundriss-light.svg` and `grundriss-dark.svg` (`dark_mode_image`), traced from the landlord's plan; rooms are `<polygon id="room-<area>">`, units cm.
- Shows temperature (orange) over humidity (blue) per sensor (Esszimmer: air pressure, purple, as a third line), the Tomas window (grey closed, red + state text open), a red battery icon under 20 %, IKEA 2 and IKEA Toothbrush (state-icon), the server cabinet (orange while vibrating) with one line per server above it ("Pi / Beefy / Tower <W>" from `sensor.<host>_plug_power`, green when `binary_sensor.<host>_up`, grey otherwise; tap opens the Uptime view, hold opens the vibration popup) and ai-server (green + watts when up). A tap opens more-info (the cabinet: Uptime), never toggles.
- WC and Dusche are too narrow on a phone, so their values sit in callout boxes (`box-wc`, `box-dusche` in the SVG) in the empty top-left corner, with a line to the sensor.
- **Add a sensor:** copy a `<<: *temp` / `<<: *hum` pair (and its battery `conditional`) and set `left`/`top` to its spot in % of the plan (x from the left, y from the top); the two labels share one spot, `transform` stacks them. Rule: no element overlaps another or crosses a wall, at desktop and at 390 px; a room too small gets a callout box.
- Test: `python3 tests/test_floorplan.py` (images, every entity on the plan and in the registry, battery threshold, room sizes ±5 % of the labelled plan).

### The default "Overview" is HA's own auto dashboard (not ours)

In HA **2026** the default landing page — the top **Overview** in the sidebar —
is HA's **auto-generated "home" dashboard** (Welcome / Areas / Summaries, plus a
**Favorites** row that auto-picks your ~8 most-used devices). It is *generated*,
not config-as-code, and **registering `dashboards.lovelace` did not replace it** —
in this HA version our dashboard simply shows up as a **second** sidebar entry
(Electricity). Nothing for it lives in `.storage`; the Favorites are automatic.

To **land on the Electricity dashboard** instead of the auto Overview, set it as
your default: avatar (bottom-left) → **Dashboard** → *Electricity* (per-user,
stored in your profile — not config-as-code).

> **Pitfall:** the old top-level `lovelace: mode: yaml` is **deprecated** (removed
> in HA 2026.8) and in current HA no longer claims the Overview slot — it leaves
> the auto "home" dashboard in place and shows your YAML as a *duplicate* Overview.
> Use the `dashboards.lovelace` form above.

Other dashboards (e.g. **Map**) stay storage-mode (UI-managed, in `.storage`).

## Smart plugs (myStrom)

Three **myStrom WiFi Switches**, each defined **entirely in YAML** via its **local
HTTP API** — no cloud, no myStrom account, **no subscription** (HA talks to the
device directly on the LAN):

| Plug | Powers | File | IP | MAC |
|---|---|---|---|---|
| **FastPi** | the FastPi server | `config/packages/plug_fastpi.yaml` | `192.168.1.151` | `3c:e9:0e:7d:85:8c` |
| **Beefy**  | the Beefy server  | `config/packages/plug_beefy.yaml`  | `192.168.1.152` | `3c:e9:0e:7c:7e:80` |
| **Tower**  | the Unraid NAS (`tower`) | `config/packages/plug_tower.yaml` | `192.168.1.248` | `3c:e9:0e:7d:13:a0` |

Local API used (all plugs — same model):

| Endpoint | Purpose |
|---|---|
| `GET /report` | `{"power":W, "Ws":.., "relay":bool, "temperature":C}` |
| `GET /relay?state=1` / `?state=0` | switch the relay on / off |

Per-plug entities (all config-as-code; `<p>` = `fastpi`, `beefy` or `tower`):

| Entity | Purpose |
|---|---|
| `switch.<p>_plug` | on/off button (template switch → `rest_command`) |
| `sensor.<p>_plug_power` | live power (W) |
| `sensor.<p>_plug_energy` | derived kWh (Riemann `integration`) |
| `sensor.<p>_plug_temperature` | plug temperature (°C) |
| `binary_sensor.<p>_plug_relay` | relay state feedback |

### AI-Server plug (Tuya, not myStrom)

Added 2026-12-14. Powers ai-server (`192.168.1.196`); the only plug that is UI-configured (built-in **Tuya** cloud integration, `.storage`), so there is no rest/switch YAML. Derived meters, cost and tariff selects are the same as the myStrom plugs: `config/packages/plug_ai.yaml` (namespace `ai_plug_*`).

| Entity | Purpose |
|---|---|
| `sensor.ai_power` | live power (W), Tuya cloud; updates only on change (constant load = few samples) |
| `sensor.ai_current`, `sensor.ai_voltage` | A / V from the plug |
| `sensor.ai_total_energy` | plug's own counter (reads 0, unused); `sensor.ai_plug_energy` is integrated from `ai_power` |
| `switch.ai_socket` | relay (powers ai-server); only `packages/ai_wake.yaml` switches it |
| `binary_sensor.ai_up` | on when `sensor.ai_power` > **15 W** (off/standby measured 7.1 W) |
| `sensor.ai_plug_*`, `select.ai_plug_*` | energy, cost, per-period tariff meters (as `<p>_plug_*`) |

**Kept separate on purpose:** ai-server (7 W standby .. ~240 W load) is **not** in the combined totals, projections, Vampire, the Uptime tab or the Overview/Measured dashboards; those stay the three low-power hosts. Everything of it lives in `plug_ai.yaml` (own tariff automation `ai_plug_apply_tariff`, `binary_sensor.ai_up`, `sensor.ai_uptime_*`) and the dashboard view **AI-Server** (`/lovelace/ai`):

| Card | Content |
|---|---|
| Gauge + plug card | live power (Standby / Idle / Load segments), status, cost rate, tariff, A/V, relay state (read-only, `tap_action: none`) |
| Energy, Cost | today / week / month / year / lifetime |
| Uptime | today, 24 h, ratios, 7-day gauge |
| Power graphs | last 24 h and last 7 days; up/down timeline 7 days; energy per day |
| Markdown | reference numbers (standby 7.1 W, idle ~88-90 W, generation ~238 W, prompt ~224 W, vision ~243 W, ~1.8 Wh / 1000 tokens), link to Grafana `ai-stats` |

The Tuya plug's own ~1.2 W is not counted anywhere. Wall-power lookup for a time window: `HomeLab-AI-Server/scripts/power-window.sh` (reads the recorder DB read-only).

**AI wake power-cycle** (`config/packages/ai_wake.yaml`, test `python3 tests/test_ai_wake.py`): AI-Server-Waker POSTs the local-only webhook `ai_wake_cycle_webhook` (secrets.yaml) when a wake got no ssh answer in 180 s (WoL does not work after a power cut), at most once per 6 h.

| Automation | Does |
|---|---|
| `ai_wake_power_push` | pushes `sensor.ai_power` to the waker (`rest_command.ai_power_push`, token `ai_power_push_token`) on change, every minute and at start; the waker cuts only with a fresh reading <= 20 W |
| `ai_wake_plug_cycle` | stores the start in `input_datetime.ai_plug_cycle_started`, `switch.ai_socket` off, 60 s, on (BIOS powers on after AC); `mode: single` |
| `ai_wake_plug_resume` | HA start: plug off and a cut began < 10 min ago → back on (a restart inside the cut) |

Never test it with a real POST while ai-server works: it cuts its power. Registered check without triggering: a GET to the webhook (POST only) does nothing.

> **⚠️ Foot-gun:** `switch.fastpi_plug` cuts power to the very host HA runs on —
> toggling it off **hard-kills Home Assistant** (and FastPi). `switch.beefy_plug`
> is a hard power switch for Beefy (pairs with its WOL / S5-poweroff automation);
> `switch.tower_plug` likewise for the Unraid NAS — cutting it mid-write risks the
> array (use Unraid's own shutdown; its WOL is `Docker/Tower-Waker`).

### ⚠️ IP addresses — static DHCP reservations REQUIRED

Each plug's YAML **hardcodes its IP**, so the addresses must never change. HA
talks to devices over **IP** (a MAC is layer-2, not routable — you can't HTTP to
a MAC), and the plain `rest:` integration has no discovery, so it cannot re-find
a device whose IP moved. The fix is a **static DHCP reservation** per plug.

Router: **AX7501-B1 → Home Networking → Static DHCP**

| Plug | MAC | Reserved IP | Band |
|---|---|---|---|
| FastPi | `3c:e9:0e:7d:85:8c` | `192.168.1.151` | WiFi 2.4 GHz |
| Beefy  | `3c:e9:0e:7c:7e:80` | `192.168.1.152` | WiFi 2.4 GHz |
| Tower  | `3c:e9:0e:7d:13:a0` | `192.168.1.248` | WiFi 2.4 GHz |

If a plug ever gets a new IP, update **both** the reservation **and** the IP in
its `config/packages/plug_<p>.yaml` (3 references), then `docker compose restart`.

> **Alternative if you dislike hardcoding:** the native myStrom integration (UI)
> uses mDNS discovery and tracks the device by its MAC-derived unique ID, so it
> auto-updates on IP change — but the device entry then lives in `.storage`
> (not committed). We chose YAML + static lease to keep everything in git.

## Plug watch (Telegram alerts)

`config/packages/plug_watch.yaml`, decisions in `config/custom_templates/plug_watch.jinja`, sent as alerts to Alertmanager (`127.0.0.1:9093`, route + layout `tg.power` in `Docker/grafana/alertmanager/`): Telegram at once, any time, one message per event.

| Alert | Fires when | Not when |
|---|---|---|
| 🔌 `PlugSwitchedUnexpectedly` (all 3 plugs) | relay on↔off, held 30 s, and HA called no `rest_command.plug_<p>_on/off` in the 120 s before | HA switched it (toggle, automation, script, Developer Tools); poll failures (`unavailable`) and glitches under 30 s |
| ⚡ `ServerPowerLost` (tower) | power > 15 W → < 1 W in one poll, relay still on, Nextcloud `:8080` still **open** at the cut (hard off) or never seen since HA started ("possibly a clean shutdown") | `:8080` answered **refused** before the cut (Unraid stops Docker first = clean shutdown); relay off (that is the relay alert) |
| ⚡ `ServerPowerLost` (beefy) | power > 15 W → < 1 W in one poll, relay still on, no HA command in 120 s and **no clean-shutdown report** from beefy in the last 300 s | beefy POSTs every clean shutdown (idle poweroff, reboot) to the webhook `beefy_shutdown_webhook` (secrets.yaml) just before it goes down (unit `beefy-shutdown-notify.service`, HomeLab-BeefyServer `Server/8-Idle-Watcher/`); sensor `sensor.beefy_clean_shutdown`; relay off (wake recovery's power cut) |

- Every clean S5 shutdown looks the same at the plug: one 0.0 W poll, then standby (beefy 0–1.4 W, tower ~2.8 W). The tower incident of 2026-11-02 00:44 had exactly that shape, so power alone cannot tell clean from hard off.
- **beefy has no power alert:** it powers off ~15×/day and has no port that is safe to poll every few seconds (`:22` trips sshd's PerSourcePenalties against fastpi, the Docker ports keep its idle watcher awake). A cut relay still alerts.
- **FastPi:** its relay going off kills HA itself; nothing can alert from here (the host's unclean-reboot alert covers it).
- Every decision is written to the logbook ("Plug watch"), alerts or not: `power 31.0 -> 0.0 W …: clean`.

| Entity | Purpose |
|---|---|
| `sensor.<p>_plug_last_command` | when HA last called the plug's `rest_command` |
| `sensor.<p>_plug_relay_stable` | relay on/off held 30 s (sampled every 5 s) |
| `sensor.tower_nextcloud_port` | `open` / `refused` / `down`, TCP connect every 5 s |
| `sensor.tower_nextcloud_port_last_alive` | last `open` or `refused` |

```bash
python3 tests/test_plug_watch.py                                   # decision macros
# 🧪 whole path (two 🧪 Telegram messages, nothing switched): HA > Settings > Automations > "Plug watch: 🧪 test alert" > Run, or
curl -X POST "http://127.0.0.1:8123/api/webhook/$(sudo grep -oP 'plug_watch_test_webhook: \K\S+' config/secrets.yaml)"
```

## Server uptime

`config/packages/uptime.yaml` derives **whether each server is up** purely from
its plug's power draw — a box counts as **up when the plug pulls > 3 W**, and at
or below 3 W it is shut off, sleeping or hibernating (a hibernating/off machine
only draws the sub-watt standby / WOL-NIC trickle, well under the threshold). No
agent on the servers, no ping — it is a side-effect of the metering already in
place. Powers the **Uptime** dashboard view (see [Dashboards](#dashboards)).

Entities (`<p>` = `fastpi`, `beefy` or `tower`; ai-server's equivalents are in `plug_ai.yaml`, shown on the AI-Server view):

| Entity | Purpose |
|---|---|
| `binary_sensor.<p>_up` | Up/Down (`device_class: running`) — on when `sensor.<p>_plug_power` > 3 W (Tower 4 W); an unavailable plug reading reads as Down |
| `sensor.<p>_uptime_today` | hours up since local midnight (`history_stats`, `type: time`) |
| `sensor.<p>_uptime_today_ratio` | % of today spent up (`type: ratio`) |
| `sensor.<p>_uptime_24h` | hours up over the last 24 h |
| `sensor.<p>_uptime_7d_ratio` | % up over the last 7 days |

The totals are computed by the built-in **`history_stats`** integration from the
binary sensor's recorded history — no extra cards or HACS needed — so the 24 h /
7-day figures start near zero and fill in as history accumulates after the
package is first added. The threshold is hardcoded (`> 3`; Tower `> 4`; ai-server `> 15` in `plug_ai.yaml`) in each binary
sensor; change it in all of them if the "up" cut-off ever needs tuning.
Note: Tower powered off still reads **~2.6 W** at its plug (PSU standby + WOL
NIC) — under the cut-off, but with the least margin of the three.

> **Why 3 W:** it sits comfortably above a hibernating/off machine's standby draw
> yet well below any running server's idle draw, so it cleanly separates the two.

## Electricity metering, tariffs & cost

`config/packages/electricity.yaml` holds the **shared tariff/price** and the
**combined "all plugs" totals**; each plug's own meters live in its
`plug_<p>.yaml` (built on `sensor.<p>_plug_energy` / `_power`).

- **Forever history** — any sensor with a `state_class` keeps **long-term
  statistics** (hourly aggregates) **forever**; only the every-5s detail is purged
  (recorder default 10 days). The dashboard's `statistics-graph` cards read these.
- **Per-plug per-period kWh** — `utility_meter` cycles per plug:
  `sensor.<p>_plug_hourly`, `…_weekly`, and tariff-split
  `<p>_plug_daily/monthly/yearly/total` → `sensor.<p>_plug_<cycle>_high` / `_low`
  (+ a `select.<p>_plug_<cycle>`).
- **Tariff (City of Zürich / EWZ)** — **HIGH** = Mon–Sat 06:00–22:00; **LOW** =
  nights 22:00–06:00 **and all day Sunday**. One automation applies the correct
  tariff to **every plug's** `select`s at 06:00 / 22:00 / on start
  (`now().weekday() != 6 and 6 <= hour < 22` → high).
  `sensor.electricity_current_tariff` shows the active one.
- **Prices — per-year table in git** — prices come from a single source of truth,
  the `sensor.electricity_tariff_now` template in `electricity.yaml`: a
  `{ year: {high, low} }` map (CHF/kWh) keyed by the current year, exposed as
  `sensor.electricity_price_high` / `_low`. Add next year's prices when EWZ
  publishes them. Because EWZ changes prices on **Jan 1** — the same instant the
  yearly and monthly meters reset — per-year and per-month costs are **exact**.
  Seeded with the **real EWZ 2026 tariffs**: high **0.2988**, low **0.1870** CHF/kWh.
- **No silent wrong numbers** — if the current year is **not** in the table, the
  price sensors go **unavailable** (they never guess with last year's price), and
  every cost sensor carries an `availability:` guard so it follows suit — you get
  a visible blank, never a plausible-looking wrong figure.
  `sensor.electricity_tariff_coverage` shows `OK` / `MISSING — add <year>` and is
  on the dashboard's *Tariff & price* card.
- **Per-plug cost (per period, resets)** —
  `sensor.<p>_plug_cost_today/this_week/this_month/this_year` =
  `high_kWh × price_high + low_kWh × price_low`. Each is tied to a meter that
  **resets at the start of its period** (so "this week" starts at 0 every Monday
  — it is *not* a running total). Lifetime cost comes from the odometer instead
  (next bullet).
  (Caveat: the single week that spans New Year prices its December kWh at the new
  year's price — a tiny, once-a-year approximation; year and month stay exact.)
- **Per-plug cost odometer** — `sensor.<p>_plug_cost_accumulated` integrates the
  live CHF/h rate (Riemann, `max_sub_interval` so it accrues even at constant
  standby power). Shown (rounded to 2 dp) as `sensor.<p>_plug_cost_lifetime` /
  `sensor.vampire_cost_lifetime` on the Lifetime view; its per-day / per-month
  *change* drives the historical **Cost per day / month** graphs. It is correct
  across tariffs and price changes because each moment is priced at the tariff
  and year's price in force at that moment.
- **Combined totals** — `sensor.plugs_total_power`, `…_energy` (lifetime kWh;
  feeds the Energy dashboard), `…_energy_today/this_week/this_month/this_year`,
  `…_cost_today/this_week/this_month/this_year`, and `…_current_cost_rate` — each
  the sum of the three plugs (fastpi, beefy, tower), plus `sensor.plugs_total_cost_lifetime` (sum of the
  three lifetime odometers). AI-Server is not part of any total (split out 2026-12-14). Tower was added 2026-10-08, so its share of every
  total starts from 0 on that day (no backfill).
- **Grand totals incl. vampire** — add the standby draw (below) on top of the three
  metered plugs: `sensor.total_incl_vampire_power` /
  `…_current_cost_rate` (live, shown as the *Total — incl. vampire* glance on
  Overview), plus per-period `sensor.total_incl_vampire_energy` (lifetime) /
  `…_energy_today/this_week/this_month/this_year` and
  `…_cost_today/this_week/this_month/this_year/lifetime`. These feed the *Total incl.
  vampire* rows the Measured view shows when the vampire toggle is on.

Shown on the dashboard's **Measured** view (live, per-period kWh + cost by tariff,
projected-year estimate, and forever day/month/power/cost graphs).

### Vampire draw (standby / parasitic loads)

`config/packages/plug_vampire.yaml` is a **virtual "plug"** (no hardware) that
sums the small always-on / off-state loads the three real myStrom plugs do **not**
meter — a myStrom plug measures only the load *behind* it, so its own electronics
draw is invisible to it and is counted here instead.

`sensor.vampire_plug_power` (W) = sum of, with a per-component attribute breakdown:

| Component | Draw |
| --- | --- |
| myStrom plug self-draw (each, ×3) | **1.4 W on / 0.9 W off** — dynamic, follows `binary_sensor.<p>_plug_relay` |
| Noctua fan + AC→DC header | 0.4 W |
| Netgear 1 GbE switch | 2.0 W |
| Power strip | 0.4 W |

Fixed part = 2.8 W; the three plugs add 2.7 W (all off) … 4.2 W (all on) → total
**≈ 5.5–7.0 W**. (A spare Tuya plug, 1.2 W, was included until it was unplugged
on 2026-10-08 — vampire history before then contains it.) `sensor.vampire_plug_current_cost_rate` prices it at the live
tariff. These are **measured** values, roughly static except the three plugs which
track their relay state. Shown as the **Vampire draw** card on Overview; a
self-draw remark also sits on each plug card. The plugs' own metered
`sensor.<p>_plug_power` values are untouched.

**Per-period energy & cost (odometer method).** So the *Show-vampire* toggle can
populate the Measured view's timeframe tables, vampire has its own history:
`sensor.vampire_plug_energy` (Riemann integration of the power) and
`sensor.vampire_plug_cost_accumulated` (integration of the price-aware cost
rate), each fed into plain day/week/month/year `utility_meter`s
(`sensor.vampire_energy_<cycle>` / `sensor.vampire_cost_<cycle>`). Because the
cost rate already carries the current tariff price, the accumulated cost — and
every per-period cost meter — is **correct across price changes without any
tariff-split meters**, so (unlike the plugs) vampire needs **no entry in the
tariff-switching automation**. The values are estimates-derived, so they stay out
of the native Energy dashboard and the bar graphs (plugs-only).

> **Seeding caveat — no backfill.** Like any HA integration, these meters only
> accrue *while the sensor exists*; HA cannot reconstruct draw from before they
> were created. So the first partial period reads low — "today" counts only from
> creation, and this-week/month/year are mid-period seeds — until each cycle rolls
> over fresh (next Mon / 1st / Jan 1), after which they are exact. Projected-yearly
> is correspondingly noisy at first. This is the same warm-up the plugs had when
> first added; it self-corrects and cannot be backfilled.

### Changing the tariff prices (add a year)

Edit the year map in `sensor.electricity_tariff_now` (in
`config/packages/electricity.yaml`) — add a `YYYY: {high, low}` row — and restart.
Enter next year's prices before Jan 1 so cost accrues at the right price from the
new year's first day. Because HA banks cost at time-of-use, editing a price only
affects consumption **from then on** — it never rewrites already-recorded cost,
and past years stay correct at their old prices.

### Native Energy dashboard (configured — UI-only)

HA's built-in **Energy** dashboard is set up (Settings → Dashboards → Energy).
It is **UI-configured and lives in `.storage/energy`** — there is no YAML for it.

- **Grid consumption** = `sensor.plugs_total_energy` (combined, all three plugs). (Only
  grid sources get cost tracking; an *Individual device* would be energy-only.)
- **Cost** = *"Use an entity with current price"* → `sensor.electricity_current_price`
  (tariff-aware). HA auto-creates `sensor.plugs_total_energy_cost`.
- The Energy panel's **date-range picker** then shows kWh **and** CHF for any
  period (hourly/daily resolution — long-term stats are hourly). Cost accrues
  **from setup onward**; historical kWh is present but past cost is not
  back-calculated.

## Areas & device location

HA **areas** (rooms) are UI/registry data in `.storage` (not YAML). The home's
rooms are:

> WC · Dusche · Eingang · Schlafzimmer Tomas · Schlafzimmer Rafi · Küche ·
> Esszimmer · Reduit · Wohnzimmer · Balkon

All three plugs live in **Wohnzimmer**, side by side. Because they're defined in YAML (no
auto-created *device*), the room is assigned at the **entity** level (in the UI:
Settings → Entities → pick entity → area). Each plug's physical entities carry
`area_id: wohnzimmer` — `switch.<p>_plug`, `binary_sensor.<p>_plug_relay`, and
`sensor.<p>_plug_power` / `_temperature` / `_energy` (15 entities total). The
derived tariff/price/cost sensors are left unassigned (calculations, not
physically located). Area assignments live in `.storage` (not git).

## Zigbee (ZHA)

Local Zigbee network via the SONOFF **ZBDongle-P** (TI CC2652P) coordinator on
the host, driven by HA's built-in **ZHA** integration (chosen over Zigbee2MQTT —
no MQTT broker / extra containers). Full hardware detail in
`/home/pi/Projects/Specs/specs.md` (Zigbee section).

- **USB passthrough** (in `docker-compose.yaml`): the dongle is mapped from its
  stable by-id path to a fixed `/dev/ttyUSB0` inside the container, plus
  `group_add: dialout` for serial access:
  ```yaml
  devices:
    - /dev/serial/by-id/usb-ITead_Sonoff_Zigbee_3.0_USB_Dongle_Plus_…-if00-port0:/dev/ttyUSB0
  group_add: [dialout]
  ```
  Add ZHA in the UI (*Settings → Devices & Services → Add → Zigbee Home
  Automation*), serial port `/dev/ttyUSB0`, radio type **znp**, 115200 baud.
- **Coordinator** shows as `Texas Instruments CC2652`, renamed to **"Zigbee
  Antenna"**. Firmware **Z-Stack 20250321** (`CC1352P2_CC2652P_launchpad_coordinator_20250321`, flashed 2026-12-23 from 20210708 with `cc2538-bsl -ewv --bootloader-sonoff-usb`, network kept via zigpy-znp `network_backup` / `network_restore`, no re-pairing; backups incl. the old image in `~/.cache/claude-work/zigbee-fw/backup/`). Transmit power: firmware default (9 dBm, no `tx_power` line): 16 and 18 dBm measured no better (spec `docs/specs/archive/zigbee-dongle-firmware.md`).
- **Dongle position:** on the USB extension cable, free-standing about 1 m high, antenna up, away from fastpi and its USB 3 drives. Moving it there (after the firmware update) doubled the dongle's own links (e.g. IKEA Toothbrush ↔ dongle 90/47 → 140/109).
- **Paired end-devices** (battery Tuya sensors, no cloud/hub):
  - Vibration `TS0210` → **Wohnzimmer**, on the server cabinet, "Vibration – Server Cabinet", entities `*.vibration_server_cabinet*` (2nd of the pair still to pair). Tried as a doorbell ring sensor at the entrance on 2026-12-22: out of reliable range there (LQI 6–63, rings not received), so a ring sensor is still open.
  - Contact/window `TS0203` → **Schlafzimmer Tomas**.
  - Clock + temp/humidity `TS0601 _TZE284_d7lpruvi` (Tuya ZTH08, 3×AAA) → **WC**, "Clock/Temp/Humid – WC" (renamed 2026-12-24; entities stay `sensor.wc_temp_humid_*`). No built-in quirk: local one in `config/custom_zha_quirks/tuya_zth08.py` (copy of the built-in ZTH08-E quirk, same datapoints as Zigbee2MQTT), loaded via `zha: custom_quirks_path` in `configuration.yaml`. The clock asks for the time itself (on join and then periodically) and the quirk answers with Zurich local time; no automation needed. A quirk change needs an HA restart and a re-pair (button ~5 s) so the device gets the time at join.
  - Temp/humidity `TS0201` (Wing, CR2032, no quirk needed) → **Wohnzimmer** and **Dusche**, "Temp/Humid – <room>", entities `sensor.<room>_temp_humid_*`.
- **Routers** (mains, extend the mesh):
  - IKEA **GRILLPLATS** plug (CHF 9.95) in Zigbee mode → **Dusche**, "IKEA Toothbrush", `switch.ikea_toothbrush` (added 2026-12-23, powers the toothbrush charger; replaced a Tuya Wi-Fi plug). Schedule from the Tuya app: on 01:01, off 03:59 daily, `config/packages/toothbrush.yaml` (test: `tests/test_toothbrush.py`). Device type Router, LQI 66 at join. Power-on behavior **Off**; it keeps routing while switched off, as long as it is in the wall.
  - 2nd GRILLPLATS → **Wohnzimmer**, next to the dongle, "IKEA 2", `switch.ikea_2` (added 2026-12-23, re-paired via the dongle 2026-12-24). Router only, a plain socket for the roommate: **always on** (power-on behavior **On**, `config/packages/ikea2_always_on.yaml` switches it back on after any off and at HA start; test `tests/test_ikea2_always_on.py`). Paired next to the dongle (in the kitchen it did not join), then moved. Pairing that worked: unplug, plug in, open *Add device*, then 8× quickly.
- **GRILLPLATS plug** (IKEA, sold as Matter over Thread; hidden Zigbee mode, found in [Zigbee2MQTT #31474](https://github.com/Koenkk/zigbee2mqtt/issues/31474)):

  | Button on the plug | Effect |
  |---|---|
  | New out of the box | Matter-over-Thread pairing for 15 min |
  | Hold ~10 s | factory reset |
  | 4× quickly | Matter mode |
  | 8× quickly | hidden **Zigbee** mode, pairs with ZHA (*Add device* open first) |

  Pairing: open *Add device* in ZHA, then 10 s reset, 4×, 8× (the 8× was enough here). Zigbee mode has on/off, identify, power-on behavior/level only: **no power metering** (no metering cluster; Matter mode has it, but needs a Thread border router + Matter server) and **no OTA** cluster, so ZHA cannot update its firmware.
- **Gotcha — `TS0203` duplicate:** it exposes the real IAS-Zone entity (cluster
  `1280`, keep) *and* a bogus On/Off entity (cluster `6`, unique-id `…-1-6`) that
  never tracks the reed switch. Disable the cluster-6 one (`disabled_by: user` in
  `.storage/core.entity_registry`, HA stopped) so the door shows once.
- **Range / mesh:** 2.4 GHz is heavily blocked by the flat's concrete walls.
  Fixes (cheapest first): USB extension cable on the dongle (in place); then mains-powered
  **Zigbee routers** — battery sensors don't repeat, only mains devices do.
  First router: the GRILLPLATS plug "IKEA Toothbrush" (above); more: another plug or a Sonoff ZBMINI/-L2 in-wall module (no free outlet). Re-pair a far sensor *next to* the new router, else it keeps its old parent.
- **Mesh 2026-12-24** (LQI 0–255, topology scan): dongle ↔ IKEA 2 208/247, IKEA Toothbrush ↔ dongle 85/127, IKEA Toothbrush ↔ IKEA 2 148/135. Children: dongle → IKEA 2, Esszimmer, Wohnzimmer, Vibration; IKEA Toothbrush → WC (204), Window – Tomas (79), Dusche. Before the firmware + position change the weak links were 17–27. Without both plugs the dongle reaches everything except the WC (14), so IKEA Toothbrush is needed for the WC; IKEA 2 is redundancy.
- **Topology map** (*Zigbee settings → Show map*): the ⟳ button starts a scan (admin only, no feedback, results about 1 min later); lines show who joined through whom, router-to-router links are not drawn. A router's line is cosmetic: routers pick their path every 15 s. Battery sensors keep their parent until re-paired (*Devices → router → ⋮ → Add devices via this device*).
- ⚠️ **ZHA registry edits** (rename, disable, area): HA holds registries in
  memory and overwrites the file on shutdown — always **stop HA first**, edit
  `.storage/core.*_registry`, then start.

## Live check (automations)

Proves an automation works in the running HA: fire it, see the entity change, put the entity back. **After every automation change, the verifier runs it** (spec: `docs/specs/archive/ha-live-check-v2.md`).

| Command | Does |
|---|---|
| `live-check login` | real canary SSO login into HA; PASS only if it lands in HA without a "Continue on this device" page; exit 0 pass, 2 fail |
| `live-check trigger <automation> <entity> <on\|off>` | fire (conditions skipped), wait ≤15 s for the state, restore the old state; exit 0 pass, 1 fail, 2 setup error |

- Example: `live-check trigger automation.toothbrush_off_at_03_59 switch.ikea_toothbrush off` (an entity already in the wanted state is flipped first, so the check proves something). About 40–60 s per run; the plug really switches (audible click).
- Access: **no stored HA token.** Each run signs the SSO canary in for real: `canary-groups.sh add homelab-users`, `canary-enable.sh`, login + TOTP in a headless browser (`scripts/ha_canary_session.cjs`), the check runs on that HA session, then all the canary's HA sessions are deleted, the group removed, the canary disabled and checked at rest (`active=False groups=[]`, else exit 2). Cleanup also on failure. One run at a time (`~/.local/state/live-check.lock`); TOTP windows shared with the other canary tests (`~/.local/state/canary-totp-counter`).
- The canary is a normal HA user (HA user "SSO Canary (test only)"), so admin-only calls (e.g. reloading automations) are not possible: after a package change, restart HA (`docker compose restart homeassistant`).
- Install: `ln -sf ~/Projects/Docker/Home-Assistant/scripts/live-check ~/.local/bin/`, completion `ln -sf ~/Projects/Docker/Home-Assistant/completions/live-check.bash ~/.local/share/bash-completion/completions/live-check` (fish: `completions/live-check.fish` into `~/.config/fish/completions/`).
- Test: `python3 tests/test_live_check.py` (fake HA and fake canary session, no login).

## Recorder (fewer disk writes)

`config/packages/recorder.yaml`: `commit_interval: 30` and 9 power / cost-rate sensors excluded from the recorder (InfluxDB keeps them for a year, Grafana shows them).

| Kept in the recorder | Why |
|---|---|
| `sensor.{fastpi,beefy,tower}_plug_power`, `sensor.plugs_total_power` (and `sensor.ai_power` for the AI-Server view) | dashboard `history-graph` "Power (last 24h)" |
| `sensor.plugs_total_energy` | native Energy dashboard |

Excluded sensors still show their live state; only the HA history graph / long-term statistics are gone. To add one back: delete it from the list and restart. Test: `python3 tests/test_recorder.py`.

## Notes

- **Bluetooth disabled.** The Pi's onboard adapter (`hci0`) is auto-detected and
  spams the log (no D-Bus in the container). It is not needed (we use WiFi +
  future Zigbee USB), so the **Bluetooth entry is disabled in the UI**
  (*Settings → Devices & Services → Bluetooth → ⋮ on the entry → Disable*). Don't delete it: `default_config` rediscovers a deleted adapter and the error comes back.
- **Animated rain-forecast map — shelved.** Evaluated Windy, meteoblue, RainViewer
  and the `weather-radar-card`. MeteoSwiss's own radar/nowcast **can't be embedded**
  in HA (its integration provides forecast *numbers* only), and the alternatives
  didn't fit cleanly. Dropped for now.

## TODO / future

- **Zigbee mesh** — pair the 2nd vibration sensor; add mains-powered Zigbee
  router(s) (Swiss Type-J pass-through plug or Sonoff ZBMINI in-wall) to reach
  the far rooms through the concrete walls; USB-extension the dongle. (Coordinator
  + first sensors already done — see the **Zigbee (ZHA)** section above.)
- **Prometheus export** — HA's built-in `prometheus:` endpoint (`/api/prometheus`)
  to feed the existing Prometheus/Grafana stack.
- **Tower plug DHCP reservation** — add `3c:e9:0e:7d:13:a0` → `192.168.1.248` on
  the AX7501-B1 (Static DHCP) so the hardcoded IP in `plug_tower.yaml` stays valid.

## Temperature probes (ESPHome, prepared 2026-11-03)

Seven DS18B20 probes on an ESP32 (`esphome/temp-probes.yaml`, ESPHome 2025.10.3, config validated offline): tower CPU cooler, VRM, RAM, PSU exhaust, HDD cage, cabinet intake and exhaust. Parts and wiring: notes site "Homelab server hardware" / chat 2026-11-03 (one 1-Wire bus on GPIO4, 4.7 kΩ to 3V3, all probes in parallel).

| Step | How |
|---|---|
| secrets | `cp esphome/secrets.yaml.example esphome/secrets.yaml` (gitignored), Wi-Fi, `openssl rand -base64 32` for `api_encryption_key` |
| first flash (USB) | `docker run --rm -v "$PWD/esphome:/config" --device /dev/ttyUSB0 esphome/esphome:2025.10.3 run temp-probes.yaml` with the ESP32 on a fastpi USB port (or build `compile` and flash from a laptop at web.esphome.io) |
| probe addresses | the boot log lists every probe ("Found dallas devices"); warm one probe in your hand to tell them apart, put each address into `temp-probes.yaml`, then `run` again (now over Wi-Fi/OTA) |
| Home Assistant | Settings → Devices → ESPHome is discovered → enter the `api_encryption_key`; entities `sensor.temp_probes_*` |
| history | InfluxDB (whole sensor domain) → Grafana "fastpi — RAM, containers & electricity", panel "Temperatures — probes (°C)" (empty until flashed) |
