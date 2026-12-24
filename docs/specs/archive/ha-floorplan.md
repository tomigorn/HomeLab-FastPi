# Home-Assistant: Grundriss view (floor plan with live values)

Status: ✅ done 2026-12-24.

## Goal
A view **Grundriss** in the YAML dashboard shows the flat as a clean floor plan with each room's current values (temperature, humidity) and whether windows are open. At a glance and readable on a phone.

## Source
- The landlord's plan (copied many times, so distorted): owner screenshots of 2026-12-24, the flat is the yellow-marked part. The originals stay out of git (they show the neighbouring flats).
- Scale: use the labelled measurements in `x` (1x = 0.92 m) and calibrate width and height separately in pixels. The printed 1 cm scale and the scale bar are only a cross-check.

| Room (plan) | HA area | Labelled measurements |
|---|---|---|
| kinder | Schlafzimmer Tomas | 3.717x × 3.598x (13.37x²), top wall 2.803x, window 1.643x |
| eltern | Schlafzimmer Rafi | 4.411x × 3.573x (15.76x²), top 3.497x, window 1.770x |
| wohnen | Wohnzimmer | 3.76x × 5.78x, inner wall 2.85x |
| diele | Esszimmer | 4.91x wide, 2.57x / 2.47x |
| (small room, top left of diele) | Reduit | 1.5x × 0.85x |
| wc | WC | from the plan |
| bad | Dusche | from the plan |
| küche | Küche | from the plan |
| balkon | Balkon | from the plan |
| corridor below wc/bad, flat door at the stairwell | Eingang | 1.321x, 0.787x, door 0.835x / 0.350x |

## Device positions (owner, 2026-12-24)
| Device | Where on the plan |
|---|---|
| Wohnzimmer Temp | wohnen, on the left wall, upper third |
| IKEA 2 | wohnen, left end of the 2.85x inner wall (bottom left corner) |
| Server Cabinet | wohnen, along the 2.85x inner wall |
| WC Clock | WC, right wall, bottom |
| Dusche Temp + IKEA Toothbrush | bad, right wall, bottom right corner |
| Esszimmer Temp | diele, right outer wall at the 4.91x line |
| ai-server | kinder (Tomas), on the right wall to eltern, middle |
| Tomas Window | kinder, window in the bottom wall, right part |

## Done-list
1. ✅ `Docker/Home-Assistant/config/www/grundriss.svg`: only the flat, 10 rooms with names, walls, doors and windows as wall gaps. Rooms with a labelled measurement are within ±5 % of it. Verify: a test reads the room sizes from the SVG and compares them with the table. **The owner checks the SVG before step 2.**
2. ✅ View **Grundriss** (now its own dashboard `/wohnung-grundriss/grundriss`, see Decisions), built-in `picture-elements` card with the SVG as its image:
   - temperature and humidity in the rooms that have a sensor: WC, Dusche, Wohnzimmer, Esszimmer (more get added later the same way); Esszimmer also air pressure
   - window Schlafzimmer Tomas at its window: closed = grey icon, open = red icon plus the word "offen"
   - battery below 20 %: a small battery icon next to that sensor's values, otherwise nothing
   - tapping a value or icon opens HA's history popup (more-info)
   - devices sit at the spots in the Device positions table
   - devices: IKEA 2 and IKEA Toothbrush as a plug icon, on = coloured, off = grey; ai-server as a server icon, up = green with watts, down = grey; Server Cabinet as an icon that turns orange while vibration is detected
3. ✅ Readable in light and dark mode, at desktop width and at phone width (390 px): no element overlaps another, every element lies completely inside its room (never over a wall or room border, never bigger than the room). Verify: in the real browser, every element's box is compared with its room polygon from the SVG, at both widths.
4. ✅ A test (`tests/test_floorplan.py`): the view exists, every referenced entity exists in the entity registry, and the image file exists.
5. ✅ README section Dashboards: the new view, how to add a sensor to the plan.
6. ✅ Verification by `verifier`: screenshots desktop light, desktop dark, phone; automated check that every element lies inside its room or callout box and touches no other element, room label or leader line, at 1280 and 390 px (passed 2026-12-24); values equal the API states; more-info opens, IKEA 2 not toggled. Seen live: window open, ai-server up, no low battery; window closed, ai-server down, low battery and vibration were not live (covered by `tests/test_floorplan.py` conditions).

## Untouched
- The other views (Overview, Measured, Uptime, AI-Server, Calculator) and HA's auto Overview.
- Entities, areas, automations, the Zigbee network.
- No HACS or custom card.

## Decisions
- 2026-12-24: the source is the landlord's plan; dimensions from the labelled `x` measurements, with width and height calibrated separately.
- 2026-12-24: rooms: kinder = Schlafzimmer Tomas, eltern = Schlafzimmer Rafi, wc = WC, bad = Dusche, diele = Esszimmer, small room next to diele = Reduit, wohnen = Wohnzimmer, küche = Küche, balkon = Balkon, corridor below WC/bad with the flat door = Eingang.
- 2026-12-24: device positions as in the table above.
- 2026-12-24 (owner): air pressure of the Esszimmer Aqara as a third line under its values.
- 2026-12-24 (owner): plug icon Swiss (`mdi:power-socket-ch`); doors as dotted lines.
- 2026-12-24 (owner, ⭐ taken): WC and Dusche are too narrow on a phone, so their values sit in callout boxes in the empty top-left corner of the plan, with a line into the room; ai-server may be on this view (exception in `tests/test_ai_plug.py`, no totals here).
- 2026-12-24 (owner): nothing overlaps, nothing is bigger than its room or crosses a wall or room border.
- 2026-12-24: spec OK (mockup `ha-grundriss`, choice A): built-in `picture-elements` (no ha-floorplan), a new view in `ui-lovelace.yaml`; shown: temperature, humidity, windows, low battery **and the devices** (IKEA 2, IKEA Toothbrush, ai-server with watts, server cabinet vibration).
- 2026-12-24: owner checked the traced plan in the mockup (with the original underneath): approved, done-list item 1's check is done. Light and dark SVG (`dark_mode_image`). Temperature and humidity stacked in one spot, without icons (colour: orange °, blue %), sizes clamp to the screen width.
- 2026-12-24 (owner, ⭐ taken): own sidebar dashboard **Grundriss** (`/wohnung-grundriss`, `config/ui-grundriss.yaml`) instead of a tab in Electricity; the AI-only test exception went away with it. Window closed state then also seen live.
- 2026-12-24 (owner, mockup `ha-grundriss-cabinet`, choice B): the server cabinet shows fastpi, beefy and tower separately (one line each, green up, grey down) above its icon, with clear space to the WOHNZIMMER label (label moved up); tap opens the Uptime view, hold the vibration popup.
- 2026-12-24 (owner, ⭐ taken): "up" green readable in both themes: `color-mix(in srgb, var(--green-color) 60%, var(--primary-text-color))` (measured 5.9:1 light, 8.3:1 dark); down lines use `--secondary-text-color` (6.5:1 / 6.1:1).
