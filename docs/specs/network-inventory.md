# Network inventory: NetAlertX + nmap baseline

## Goal
See every LAN device and every open port, alerts through Alertmanager (option A of the security comparison, owner 2026-11-30).

## Decisions (owner 2026-12-23, all ⭐)
- Alert on a new device only (not on a known device going offline).
- LAN `192.168.1.0/24` only, not the VPN range.
- A new open port alerts; the owner accepts it into a reviewed baseline, no auto-accept.
- NetAlertX LAN/VPN only (LAN wildcard DNS, no public record), SSO group `homelab-admins`.

## Design
- **Ports:** `Server/4-Security-Monitoring/network_scan.py`, timer 04:36 nightly (inside beefy's window, so its ports are seen). nmap ARP discovery + SYN scan of the top 1000 TCP ports, as `pi` with ambient CAP_NET_RAW/NET_ADMIN (no root, no setcap). Diff against `/var/lib/network-scan/baseline.json` (private: MACs, IPs), keyed by MAC. Textfile metric `network_scan_new_port{device,ip,port}`; `accept` takes ports into the baseline.
- **Devices:** `Docker/NetAlertX` (host network, root by design, 256M), ARP scan every 5 min, `/metrics` with bearer token scraped by Prometheus; `netalertx_new_devices` stays > 0 until the owner unticks New in the UI.
- **Alerts:** `grafana/prometheus/rules/network-inventory.yml`: `NetworkNewOpenPort`, `NetworkNewDevice` (warning, Telegram + mail), `NetworkScanStale`, `NetAlertXDown` (digest).
- **Firewall:** `host-input-guard.sh`: Traefik → 20211, Prometheus → 20212; both stay closed to the LAN.

## Done-list
- [x] Tests first, watched failing: `test_network_scan.py` (new port → metric 1, baselined port → none, closed port no alert, accept), `network-inventory_test.yml` (promtool: per-port alert, stale scan, new device, NetAlertX down).
- [x] Real nmap scan: 19 hosts, 33 open ports, 24 s, 27.5 MB RAM peak (estimate 20–50 MB); baseline = state of 2026-12-23 03:11.
- [x] NetAlertX discovers the LAN: 21 devices (19 hosts + gateway entries, same as nmap); the devices of 2026-12-23 03:25 marked known (the first scan would otherwise alert on every device).
- [x] Alert path end to end: a fake new port (`tcp/65001`) → `NetworkNewOpenPort` firing in Prometheus and in Alertmanager, metric restored after.
- [x] SSO: unauthenticated → 302 to the login; the canary (real login with TOTP, without `homelab-admins`) gets "Permission denied"; the UI itself renders (direct). The canary allow-list has no admin group on purpose, so the signed-in positive path is the owner's first visit.
- [x] Post-update check NetAlertX 5/5, policy 0 violations; smoke test 206/1 (the 1 = Prometheus targets still "unknown" after the recreate, no target down); Traefik log: no errors from this change.
- [ ] After a week: RAM on `fastpi-resources` vs the estimates (NetAlertX ≤ 256M, scan ~30 MB).

## Not chosen now
AIDE file integrity, weekly nuclei from outside, CISA KEV marking, Greenbone by hand.

## Known limits
- NetAlertX logs its API token in clear text at every start (container log, `./log`); the token only opens the NetAlertX API, which only Prometheus can reach.
- tower is mostly asleep: its ports show up as new the first time the nightly scan finds it awake; accept them then.
- Phones and laptops with a private (random) MAC never alert on ports (owner 2026-12-23): ports come and go with sleep, and a flatmate's or guest's device is not ours to fix. A new open port on one goes unnoticed; the device itself still alerts through NetAlertX.
