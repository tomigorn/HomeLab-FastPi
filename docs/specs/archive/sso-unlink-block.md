# SSO unlink block

## Goal
No one can unlink an account from the Holy Grail SSO. Unlinking would lock out a user who can only log in through SSO. Traefik refuses the unlink calls with 403. The apps hide the unlink buttons. A real unlink is only possible on the host itself, through a shell.

## Done-list
✅ verified 2026-11-27 (verifier) · ✋ owner's check. Built: fastpi d353edb, 9ddf258; beefy d58363e (`Jellyfin/scripts/unlink-hide.py`, `Seerr/indexer-bar/www/unlink-hide.css`, checks `jf.unlink-hide`, `jfb.unlink-hide`, `seerr.unlink-hide`).

| # | Item | Check |
|---|---|---|
| ✅ 1 | Jellyfin (`jellyfin` and `jellyfin-beta` hosts, OIDC plugin 0.3.5, not 9p4 SSO): `DELETE /oidc/link` (profile) and `DELETE /oidc/admin/users/{id}/link` (admin) return 403, for any case, with or without the `/emby` or `/mediabrowser` prefix. A 403 never wakes beefy. | `curl` against each path returns 403. The Traefik access log shows no forward to the gate. |
| ✋ 2 | Jellyfin SSO login still works: `/sso/OID/start/…`, the redirect and the auth step. Quick Connect still works too. | Real login with Holy Grail in the browser, plus one Quick Connect login |
| ✅ 3 | Seerr (`requests`): `DELETE /api/v1/user/*/settings/linked-accounts/*` returns 403. The installed build's routes are `/linked-accounts/plex`, `/jellyfin` and `/:acctId` (the OIDC link); all three are covered. | `curl` returns 403. The Seerr page still loads after login. |
| ✅ 4 | Audiobookshelf: `PATCH /api/users/*/openid-unlink` returns 403. | `curl` returns 403. Logging in to ABS still works. |
| ✅ 5 | The Jellyfin profile page no longer shows "Unlink account" (custom CSS on beefy). | `verifier` takes a screenshot of `/web/#/userprofile` on a phone-sized screen. |
| ✅ 6 | Seerr Settings → Linked Accounts shows no unlink or delete button. | `verifier` takes a screenshot. |
| ✅ 7 | `docker logs traefik` shows no errors, and `Docker/_global/scripts/smoke-test.sh` is green. The smoke test gets new checks for items 1, 3 and 4. | Run the real command. |
| ✅ 8 | Traefik README section "Unlink blocked" (done); beefy Jellyfin and Seerr READMEs get one line in the beefy session: "Unlink is blocked; break-glass = shell on host". | Read it. |

## Untouched
- SSO login, Quick Connect, and the existing password-login block.
- Grafana, Nextcloud, HA, Portainer and wg-easy. These apps have no unlink action.
- Authentik itself. It has no login sources, so there is nothing to unlink.
- Traefik is not restarted; the dynamic config reloads on its own.

## Decisions
- 2026-11-27: Block at Traefik and hide the buttons (option A).
- 2026-11-27: The block applies to admins too. The break-glass is a shell on the host.
- 2026-11-27: Found while building: Jellyfin runs the official OIDC plugin 0.3.5, not 9p4 SSO. Its unlink button has class `button-delete`, so it can be hidden by CSS.
- 2026-11-27: The CSS part (items 5 and 6) lives in the beefy repo `HomeLab-BeefyServer` and is done in a separate session there.
- 2026-11-27: Seerr renders Delete only for a user with a password or more than one link, so the canary has none. Item 6 is proved on Seerr's real row markup (fixture) plus the live page. Beta item 5: CSS set and checked by `jfb.unlink-hide`; no screenshot, because the canary has no OIDC account on the beta.
