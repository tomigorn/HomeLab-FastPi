# NetAlertX

LAN device inventory: an ARP scan of `192.168.1.0/24` every 5 minutes; a device it has never seen is flagged New and Prometheus alerts (`NetworkNewDevice`). Open ports are the nightly nmap scan's job (`Server/4-Security-Monitoring/README.md`, "LAN port inventory"). Spec: `docs/specs/network-inventory.md`.

| What | Where |
|---|---|
| UI | https://netalertx.holy-grail.ch (LAN/VPN only, SSO, group `homelab-admins`) |
| Image | `ghcr.io/netalertx/netalertx`, tag in `.env` |
| Data (DB, `app.conf`) | `./data` (SSD, uid 20211, gitignored: MACs and device names) |
| Logs | `./log` (uid 20211, gitignored) |
| Metrics | `:20212/metrics`, bearer auth with the API token from `.env`; Prometheus job `netalertx` reads its copy in `grafana/secrets/` |
| Alerts | `grafana/prometheus/rules/network-inventory.yml`: `NetworkNewDevice`, `NetAlertXDown` |
| SSO | `Authentik/scripts/provision-netalertx-sso.py` |
| Route | `Traefik/traefik/dynamic/netalertx.yml` |

## How it is wired
- Host network (ARP needs it), root by design: `_global/docs/container-hardening.md`.
- UI listens only on the traefik_proxy gateway `172.24.0.1:20211`; the API binds `0.0.0.0:20212` (hard-coded upstream), so `host-input-guard.sh` lets only Traefik (20211) and Prometheus (20212) in and HOST-LAN-GUARD drops both from the LAN.
- Settings come from `APP_CONF_OVERRIDE` in the compose file (subnet, schedule, token, port); the UI can change the rest, stored in `data/config/app.conf`.
- No NetAlertX publishers (mail, Telegram): alerts go through Alertmanager like everything else.

## Use
- New device alert: open the UI → Devices → filter New. Known: untick "New Device" (the alert clears with the next scrape). Unknown: find it, block it on the router.
- Device names: set them in the UI, they stay in `./data`.

## Commands
`fastpi, ~/Projects/Docker/NetAlertX:`

    docker compose up -d                 # start / apply compose changes
    docker logs --since 10m netalertx | grep -v API_TOKEN   # the app logs its token at start
    sudo install -d -o 20211 -g 20211 -m 0700 log log/plugins data   # fresh checkout: owner of the bind mounts

Token rotation: new value in `.env`, the same into `grafana/secrets/netalertx_token` (owner 65043, 0400), `docker compose up -d` here, then `docker compose up -d prometheus` in `Docker/grafana`.
