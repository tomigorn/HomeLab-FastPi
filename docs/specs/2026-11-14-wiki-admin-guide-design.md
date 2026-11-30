# Wiki admin guide — design (2026-11-14)

## Intent
The owner wants an admin-only part of the wiki, behind the SSO, to document admin steps in plain language: invite a friend (invite link), add someone to a group (what each group gives), and similar everyday admin tasks. Friends must not see it.

## Decided (owner)
- Part of the wiki, behind the SSO, visible to admins only. First pages: invite a friend, add someone to a group, "etc." (everyday admin tasks).

## Builder's calls (mine)
- **Separate host `wiki-admin.holy-grail.ch`** with its own Authentik proxy app ("Admin guide", slug `wiki-admin`) bound to **homelab-admins** only — the standard per-host pattern used everywhere (one forward-auth app per host). Path-based restriction on wiki.holy-grail.ch was rejected: Authentik forward auth authorises per host, and a header check in Caddy would be a custom mechanism.
- **Same `wiki` container** serves both hosts (Caddy host matchers): `/srv` = guide, `/srv-admin` = admin guide (second read-only mount `./www-admin`). No new container, no extra RAM.
- **Second MkDocs config** `site-admin/mkdocs.yml` (same theme/extensions as the guide, title "Holy Grail Admin Guide"), built by `build.sh` into `www-admin/` (strict). Shares nothing secret; the repo is public, so no secrets, no real names, no mail addresses, no usernames other than placeholders.
- **Traefik** `dynamic/wiki-admin.yml` like `wiki.yml` (outpost router, `authentik@file`, rate limit, the same secure headers incl. CSP).
- **Authentik:** new idempotent script `scripts/provision-wiki-admin-sso.py` (like `provision-wiki-sso.py`, plus a policy binding to group `homelab-admins`; prints no secrets). Tile via `dashboard-look.py`: section "Account", "Admin guide", icon `fa://fa-user-shield`; tests in the existing test files.
- **Cloudflare public hostname** `wiki-admin.holy-grail.ch` → Traefik: owner's step (dashboard-managed tunnel).
- **Content (from the repo's own docs only, mainly `Docker/Authentik/README.md`):** Home (what this is, links to Authentik admin, the reminders/notes pages), **Invite a friend** (create invitation: Directory → Invitations → Create, flow `enrollment`, expiry, single use; copy the link; send it with the guide's getting-started link; what the friend gets automatically), **Give or remove access** (table: group → what it unlocks → how to add/remove: Directory → Groups → group → Users), **Disable or remove a person** (deactivate vs delete), anything else the README documents as a routine admin step (e.g. reset a lost authenticator if documented). Plain simple English, short, tables and numbered steps.
- **Checks/docs:** `post-update.d/Wiki.sh` gains admin-host checks (admin index 200 via Host header, not-found 404); CUSTOMIZATIONS row updated; smoke-test entry like the wiki's; blackbox probe list like wiki's; Wiki README; checklist unchanged (same project).

## Non-goals / anti-goals
- No secrets, tokens, real user names or mail addresses in the repo.
- Friends must never reach the admin pages (no route without the admin-bound app).
