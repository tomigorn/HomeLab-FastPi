# Home-Assistant: Zigbee dongle firmware update, transmit power, position

The SONOFF ZBDongle-P (CC2652P) runs Z-Stack 20210708. Its links are the weakest in the mesh (IKEA Toothbrush hears IKEA 2 at 127, the dongle at 47 from the same spot), and it keeps a garbled stale child entry of "Window – Tomas". Goal: current firmware, a set transmit power, a better position, measured before and after.

## What it does
1. **Baseline**: 3 automatic topology scans (20 min apart, `zigpy_config: topology_scan_period: 20`, live since 2026-12-23) **with** the IKEA plugs, then 3 scans **without** them (both unplugged): all router and sensor LQIs into a table.
2. **Backups** (HA stopped, port free): ZHA network backup with `zigpy_znp.tools.network_backup` and NVRAM backup with `nvram_read`, plus a **read of the whole current firmware** (`cc2538-bsl -r`, the way back to 20210708, since that image is no longer published), from a host venv in `~/.cache/claude-work/zigbee-fw/` (no one-off container); HA `config/` incl. `zigbee.db` and `.storage` copied. Each backup checked (file size, JSON parses, contains PAN ID / network key / devices).
3. **Firmware**: `CC1352P2_CC2652P_launchpad_coordinator_20250321.hex` (zigbee2mqtt.io names the launchpad variant for the ZBDongle-P; sha256 `c2d3a05f…a1ff`), flashed with `cc2538-bsl -ewv -p <dongle> --bootloader-sonoff-usb` (pinned commit 70cb9f7) from the same venv. HA stays stopped the whole time.
4. **Restore + start**: `network_restore` from the backup, then HA start; ZHA starts without errors, all 9 devices report within 10 min (battery sensors on their next report).
5. **Transmit power**: `zha: zigpy_config: znp_config: tx_power: <value>` (decision below), HA restart, ZHA starts without errors.
6. **Position**: owner moves the dongle (USB extension cable is in place): free-standing, about 1 m high, antenna up, ≥50 cm from fastpi and its USB 3 drives.
7. **After**: 3 scans with and 3 without the IKEA plugs, same table, before/after compared (owner: maybe the dongle alone is good enough after the update). Then `topology_scan_period` back to the default (remove the line), the ghost entry checked.

Downtime: Zigbee about 15–20 min (steps 2–4), HA about 1 min (step 5). The toothbrush schedule (01:01 / 03:59) is not in that window if done during the day.

## Done-list
- [x] Baseline table (3 scans) before any change (A with plugs, B without)
- [x] Backups exist and are checked before the flash
- [x] Firmware reads 20250321 after the flash (ZHA network information / zigbee.db metadata)
- [x] All 9 devices report again without re-pairing; afterwards WC, Window, Dusche and IKEA 2 re-paired on purpose for a better parent
- [x] tx_power 9 / 16 / 18 dBm tested, ZHA starts without errors each time; default kept (no line)
- [x] After tables (3 scans each, with and without plugs, new position): dongle links compared with the baseline (README "Mesh 2026-12-24"); ghost child `38:08:38:6a:88:86:c1:7a` gone
- [x] Scan period back to default (configuration.yaml identical to git HEAD); README Zigbee section (firmware, tx_power, position, before/after); no `CUSTOMIZATIONS.md` row: tx_power stays default
- [x] Verifier checks the result (8/8, 2026-12-24); smoke test green (206 pass, 0 fail)

## Follow-ups
- Temp/Humid – Dusche was in no child table after its first re-pair (orphan, map "Unknown parent", silent after 02:00); re-paired again 02:28 with a longer button press (~20 s): child of IKEA Toothbrush, LQI 253.
- IKEA 2 always on: `config/packages/ikea2_always_on.yaml` (owner 2026-12-24).

## Rollback
- Flash fails or the network does not come back: flash again (the chip starts its bootloader by itself when no valid image is present), `network_restore` from the backup; worst case re-pair devices.
- Old 20210708 image: looked up and downloaded before the flash if still available, else noted as "no way back to 20210708".

## Decisions
- 2026-12-23: owner "we do all these": firmware update, transmit power, position check.
- 2026-12-23: tx_power tested 9 / 16 / 18 dBm (3 scans each, old position): no measurable gain above the default; owner chose the firmware default 9 dBm (no tx_power line).
