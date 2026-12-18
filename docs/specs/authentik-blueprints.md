# Authentik: customizations as blueprints

Status: 📋 spec for the owner's OK (2026-12-18); starts after tonight's 2026.11.1 upgrade

## Goal
Owner 2026-12-18: "move the customization scripts to blueprints, one at a time, each with validation and the post-update check. That way no update can silently reset our customizations again."
Trigger: the 2026.11.1 try reset the login flow title, the password-change prompt binding and the unique-email binding (plus the 8-character stock password policy); rolled back. Notes: `~/notes/docs/authentik-2026-11-upgrade.md`.

## Facts this design rests on
Checked in the code of the running image (2026.8.6, `authentik/blueprints/v1/tasks.py`, `apps.py`), the 2026.11.1 image and the [blueprint docs](https://docs.goauthentik.io/customize/blueprints/).

| Fact | Consequence |
|---|---|
| The worker discovers files under `/blueprints` on start, hourly (random minute) and on file create/modify (watchdog); it applies a file only when its sha512 differs from `last_applied_hash` | Our unchanged files are **not** re-applied after an upgrade by themselves; an explicit apply after the upgrade is needed |
| `state: present` updates only the listed `attrs` (partial update), creates if missing; a whole file is one transaction, invalid = nothing applied, instance status `error` | Each file lists only the fields we customize; a missing stock object makes the file fail loudly, not half-apply |
| An M2M attr (`validation_policies`) is replaced as a whole list | Every prompt stage's full list lives in **one** file (vault hint and unique-email share `invitation-enrollment-prompt-credentials-enrollment`) |
| Stock blueprints set what got reset: `flow-default-authentication-flow.yaml` / `-source-*` title "Welcome to authentik!", `flow-password-change.yaml` `length_min: 8` and `validation_policies: [default-password-change-password-policy]`, `flow-default-user-settings-flow.yaml` `validation_policies: [default-user-settings-authorization]` | These are the stock blueprints that override us; cause of the re-apply not proven (2 of the 3 files are byte-identical 8.6 → 11.1, so not the hash check; 2026.11 notes: managed blueprints are applied during an upgrade). The design does not depend on the cause |
| `ak apply_blueprint --dry-run <path>` exists (2026.8.6 and later): validates inside a rolled-back transaction; 2026.11 adds `POST /api/v3/managed/blueprints/validate/` | Validation without writing |
| `schema.json` of 2026.8.6 and 2026.11.1: brand, flow, stages, prompts, policies, bindings, applications, providers, groups, users are models; **no tenant / `SystemSettings`** | Footer links, event retention, avatar source stay scripts |
| A file edited under the mounted dir is applied within seconds (watchdog) | Validate before a file lands in `custom/`; an edit there is a live SSO change |

## Script → blueprint, in order (one at a time, lowest risk first)
Files in `Docker/Authentik/blueprints/custom/`, numbered = apply order.

| Step | Script | Blueprint | Objects (all `state: present`) | Why here |
|---|---|---|---|---|
| 1 | `flow-titles.py` | `10-flow-titles.yaml` | Flow `default-authentication-flow`, `default-source-authentication` → "Sign in", `default-source-enrollment` → "Pick a username" (`title` only) | reset by 2026.11; cosmetic, lowest risk |
| 2 | `password-policies.py` | `20-password-policies.yaml` | PasswordPolicy `enrollment-password-policy`, `default-password-change-password-policy`: 15+, HIBP 0, zxcvbn ≥ 2, static rules, error message | reset by 2026.11 (stock min 8); not bound to stages, so low risk |
| 3 | `password-vault-hint.py` | `30-prompt-validation.yaml` | ExpressionPolicy `password-check-vault-hint`; full `validation_policies` of `stage-default-oobe-password`, `Change your password`, `default-password-change-prompt`, `invitation-enrollment-prompt-credentials-enrollment` (lists taken from the live state after tonight; 2026.11's oobe stage also has `policy-default-oobe-base-url-valid`, kept) | reset by 2026.11; every password form |
| 4 | `unique-email.py` | same file `30-prompt-validation.yaml` | ExpressionPolicy `unique-email`; `default-user-settings` list = `default-user-settings-authorization` + `unique-email` | reset by 2026.11; shares the enrollment stage list with step 3 (until step 4 the file references `unique-email` with `!Find`, the script still owns its expression) |
| 5 | `flow-hardening.py` | `50-flow-hardening.yaml` | AuthenticatorValidateStage `default-recovery-mfa` (deny, static/totp/webauthn); EmailStage `enrollment-email-verify`, `default-recovery-email` token expiry 10 min | not reset so far; recovery path |
| 6 | `login-one-page.py` | `60-login-one-page.yaml` | IdentificationStage `default-authentication-identification` `password_stage` → `default-authentication-password`; rollback = remove the entry and apply the stock value | every login, so later |
| 7 | `session-ttl.sh` (login stage part) | `70-session-ttl.yaml` | UserLoginStage `default-authentication-login` session duration + remember-me offset (values from live) | every login; the proxy-provider TTL stays with the provision scripts |
| 8 | `dashboard-look.py` + brand title/logo/favicon | `80-brand-dashboard.yaml` | default Brand (title, logo, favicon, custom CSS); Application look fields per slug | only if Q1 says so |

**Stays a script**

| Script | Reason |
|---|---|
| `footer-links.py`, `event-retention.py`, `Avatar-Picker/scripts/provision-authentik.py` (avatars) | tenant / `SystemSettings` is no blueprint model; event retention also rewrites existing events |
| `provision-*-sso.py/.sh`, `apply-sso-env.py`, `remove-cve-feeds-sso.py` | client ids and secrets leave into other projects' secret files (some on beefy); blueprints cannot hand out a generated secret; one-off removal |
| `provision-media-groups.py` | groups + app bindings tied to the provision scripts; not reset by upgrades |
| `provision-admin-account.py`, `canary-*.sh`, `canary_login_test.py` | users, passwords, TOTP devices, a canary enabled and disabled per test |
| `sso-geo-policy.py/.sh`, `ai-mfa.py/.sh`, `lockout-bind.sh`, `lockout-apply.sh` | own objects no stock blueprint touches; apply/rollback wrappers with DB dump, canary and auto-rollback (Q2) |
| `app-cache-on-group-change.sh`, `fetch-app-icons.sh`, `restore-report-tile.sh` | host timer, files in the media store, one-off restore |
| tests (`lockout-engage-test.sh`, `*browser-test*`, `test_*.py`) | tests |
| `blueprints/*.yaml` (enrollment, Nextcloud, Audiobookshelf) | stay unmounted and applied by hand (README "Blueprints" decision); not part of this |

## How
- `docker-compose.yaml`: `./blueprints/custom:/blueprints/custom:ro` on server and worker (worker discovers and applies, server for `ak apply_blueprint`). Only `custom/` is mounted. Adding the mount recreates server + worker: owner's yes first.
- Each file: schema line `# yaml-language-server: $schema=https://goauthentik.io/blueprints/schema.json`, `metadata.name: holy-grail-<topic>`, description label, `identifiers` by name/slug of the existing object, references with `!Find`, only the customized attrs, no secrets, no `!Env`.
- **Validation** (`scripts/blueprints-validate.sh <file>`): pipes the file into `ak shell` → importer `validate()` (rolled back, writes nothing), prints valid or the log lines; works on drafts before they land in `custom/`. Runs on every file in the tests and before every edit.
- **Apply after an upgrade**: `docker compose exec -T server ak apply_blueprint custom/<file>` for each file in name order, after the worker's own discovery finished (stock instances `successful`). Part of the attended upgrade runbook (Q5).
- **Post-update check**: new line `authentik.blueprints`: every `custom/*.yaml` has an enabled instance, status `successful`, `last_applied_hash` = file hash → `n/n`. The existing object lines (`authentik.flow-titles`, `password-min`, `password-vault-hint`, `unique-email`, `flow-hardening`, `login-one-page`, `session-ttl`) stay as the proof of the real state.
- **Fallback**: the script stays untouched (and in the upgrade runbook) until its blueprint has survived one real upgrade with the check green; then the script, its test and its runbook line are removed, the CUSTOMIZATIONS row's Reapply column points to the blueprint.
- Sandbox (if Q3 yes): throwaway Postgres + Authentik 2026.11.1 on an `internal` network, no ports, no Traefik, own volume, restored from `backups/authentik-db-2026-12-18-post-2026.11.1-failed.dump` (holds exactly the reset state); removed after the run.

## Done-list (per step 1–8, unless noted)
| # | Item | Verified by |
|---|---|---|
| 1 | Mount in server + worker, read-only (once) | `docker exec authentik-worker ls /blueprints/custom`, write attempt fails; `canary-verify.sh` → SSO_VERIFY_OK; `docker logs traefik --since 5m` clean |
| 2 | File valid | `blueprints-validate.sh` on live → valid; a broken copy → invalid, nothing written |
| 3 | Reset repaired (sandbox) | sandbox: object in reset state → apply → customized; stock blueprint re-applied → reset again → custom applied → customized (the upgrade order) |
| 4 | Live apply (owner's yes per step: flows, stages and policy bindings of the SSO) | instance `successful`, `authentik.blueprints` → n/n |
| 5 | Real state | the step's existing post-update line green; whole `post-update.d/Authentik.sh` green |
| 6 | Login works | `canary-verify.sh` → SSO_VERIFY_OK; steps 3, 4, 6: `--wrong-password` one neutral error; step 4: unique-email `2/2 blocks free ok throttle ok` |
| 7 | Checked by someone else | `verifier` agent runs 2–6 |
| 8 | Docs | README "Blueprints", CUSTOMIZATIONS rows, this spec, roadmap |
| 9 | Script retired after one survived upgrade | post-upgrade check green without running the script; script removed in its own commit |

If Q3 is no: item 3 is replaced by the dry-run on live plus the next real upgrade (item 9), said plainly in the report.

## Untouched
- Authentication flow logic beyond the existing customizations (no new stages, no order changes).
- CrowdSec, Traefik forward auth, Traefik routes.
- Tonight's upgrade and `scripts/upgrade-2026.11.sh` (built separately).
- The unmounted `blueprints/*.yaml`, the provision scripts, the canary.

## Decisions
- 2026-12-18, owner: yes; blueprints one at a time, each with validation and the post-update check; start after tonight's upgrade.
- Only `blueprints/custom/` is mounted; the README decision against mounting `blueprints/` keeps holding for the other files.
- One file for all prompt-stage validation lists (M2M lists are replaced whole).
- The old script stays as fallback until its blueprint survived one upgrade.

## Open questions
- **Q1 Scope: dashboard look and brand as blueprints too?** Matters because tiles change often and an apply would revert UI edits; the post-update check parses `dashboard-look.py`. Options: ⭐ later, as step 8 after steps 1–7 are done (check rewritten then); now in the same run; never (stays a script).
- **Q2 Geo policy, AI MFA, lockout as blueprints?** Options: ⭐ stay scripts (no stock blueprint touches them, their wrappers dump, canary-check and roll back by themselves); convert after Q1.
- **Q3 Sandbox for the repair test?** The repo allows only `ctest.sh` (read-only, no network), where Postgres cannot run. Options: ⭐ allow a one-off throwaway compose (internal network, no ports, removed after each run; about 1 GB RAM of the 2.5 GB available, at a quiet hour), which proves the repair on the real reset DB; no sandbox: dry-run on live only, proof comes with the next real upgrade.
- **Q4 Blueprint instances or explicit apply only?** Options: ⭐ instances (auto-applied on file change, status visible in Admin → Customization → Blueprints, readable by the check); label `blueprints.goauthentik.io/instantiate: "false"` (only explicit applies, nothing goes live on a git pull, but no status for the check).
- **Q5 Who runs the apply after an upgrade?** It writes stages and bindings of the SSO, which needs a yes. Options: ⭐ step of the attended upgrade runbook (Authentik upgrades are attended anyway, DB migrations); standing yes for `update-project.sh` to apply them after any Authentik image change, including unattended patch updates.
