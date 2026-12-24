# Home-Assistant: hass-oidc-auth 1.2.1 → 1.4.0 (no "Continue on this device" page)

The SSO login into HA ends on a "Logged in! Continue on this device / Use a code from another device" page. hass-oidc-auth 1.4.0 (2026-12-01): "The desktop sign-in no longer waits on a finalize screen but continues straight into Home Assistant"; the mobile app's code login moves to `/auth/oidc/device`; it also carries security fixes (one rated Moderate, GHSA-pf5x-j46r-h8g8; 1.3.0: GHSA-qq92-c2rf-6p3h).

## What it does
- Vendored component updated per README "Installing / updating the component": `hass-oidc-auth.zip` v1.4.0, sha256 `b0d27b81…a0fb` (asset digest), backup of `custom_components/auth_oidc/` first.
- Release notes checked: 1.3.0 linking once (we have `automatic_user_linking: false`), new optional keys `require_existing_user`, `roles.read_only` (not used); 1.4.0 no config changes. Our YAML stays as is.
- New real check `live-check login`: canary SSO login into HA, FAIL if a "Continue on this device" / finalize page shows up, PASS when it lands in HA directly.
- Post-update check `ha.oidc-vendored` and `CUSTOMIZATIONS.md` row → 1.4.0; README update block, Companion app note (`/auth/oidc/device`).

## Done-list
- [x] `live-check login` fails on 1.2.1 (finalize page seen), passes on 1.4.0
- [x] Unit test for `login` (fake session) fails first, then passes
- [x] Zip digest matches the release asset; manifest reads 1.4.0; backup of the old tree exists
- [x] HA starts, no auth_oidc errors or new repair issue in the log; `/auth/providers` → empty or `auth_oidc`, never `homeassistant`; smoke test green; post-update checks `ha.*` pass
- [x] `/auth/oidc/device` answers (200)
- [x] ➖ Companion app code login: not checked, owner does not use the app (2026-12-24); `/auth/oidc/device` answers 200
- [x] Verifier runs the real login (7/7, 2026-12-24); README, CUSTOMIZATIONS, roadmap, notes item 27 updated

## Notes
- 1.4.0 hides `auth_oidc` from `/auth/providers` until a login has started (`endpoints/auth_providers.py`); the smoke test and `ha.sso-only` now accept empty or `auth_oidc`, still fail on `homeassistant`.

## Rollback
`sudo rsync -a --delete` the backup tree back into `custom_components/auth_oidc/`, `docker compose restart`, `live-check login` and `/auth/providers` again.

## Decisions
- 2026-12-23: owner OK for the update (coordinator list item 27); 2026-12-24 "start now and here".
