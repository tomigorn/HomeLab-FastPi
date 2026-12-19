# Authentik: customizations as blueprints

Status: 🔨 steps 1–7 live 2026-12-19 (zero effective change on live, sandbox-proven); open: done-list 7 (verifier), 9 (retire scripts after one upgrade), step 8 (dashboard/brand, last)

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
| 3 | `password-vault-hint.py` | `30-prompt-validation.yaml` | full `validation_policies` of `stage-default-oobe-password`, `Change your password`, `default-password-change-prompt`, `invitation-enrollment-prompt-credentials-enrollment` (lists = live state 2026-12-19; the oobe stage on live has only the vault hint, the stock `default-oobe-base-url-valid` was never bound because the OOBE instance is disabled); both expression policies (bodies) in the same file | reset by 2026.11; every password form |
| 4 | `unique-email.py` | same file `30-prompt-validation.yaml` | `default-user-settings` list = `default-user-settings-authorization` + `unique-email` | reset by 2026.11; shares the enrollment stage list with step 3 (the file also owns both expression bodies, see Decisions) |
| 5 | `flow-hardening.py` | `50-flow-hardening.yaml` | AuthenticatorValidateStage `default-recovery-mfa` (deny, static/totp/webauthn); EmailStage `enrollment-email-verify`, `default-recovery-email` token expiry 10 min | not reset so far; recovery path |
| 6 | `login-one-page.py` | `60-login-one-page.yaml` | IdentificationStage `default-authentication-identification` `password_stage` → `default-authentication-password` (+ `user_fields` email, username, unchanged stock value the serializer requires); rollback = remove the entry and apply the stock value | every login, so later |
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
- **Apply after an upgrade** (`scripts/apply-blueprints.sh [--dry-run]`): waits until every enabled stock instance is applied at its file's hash, then `ak apply_blueprint custom/<file>` for each file in name order, then n/n. A fixed step of every upgrade script (Q5), README "After every upgrade".
- **Post-update check**: new line `authentik.blueprints`: every `custom/*.yaml` has an enabled instance, status `successful`, `last_applied_hash` = file hash → `n/n`. The existing object lines (`authentik.flow-titles`, `password-min`, `password-vault-hint`, `unique-email`, `flow-hardening`, `login-one-page`, `session-ttl`) stay as the proof of the real state.
- **Fallback**: the script stays untouched (and in the upgrade runbook) until its blueprint has survived one real upgrade with the check green; then the script, its test and its runbook line are removed, the CUSTOMIZATIONS row's Reapply column points to the blueprint.
- Sandbox (Q3): throwaway Postgres + Authentik 2026.11.1 on an `internal` network, no ports, no Traefik; per step (a) the reset-state dump `…-post-2026.11.1-failed.dump`: custom → stock `default/*` → custom, owned fields compared with live; (b) a fresh live dump with worker + server: discovery applies the files, every field compared with live. Uses the live secret key (read-only file mount): with a throwaway key the keyed `!Env` hash of `default-brand.yaml` differs and boot re-applies the stock cascade. Removed after each run.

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
- 2026-12-18, owner: "all ok" = spec OK with every ⭐: Q1 dashboard/brand later as the last step; Q2 geo, AI MFA, lockout stay scripts; Q3 throwaway Authentik sandbox on an internal network, removed after each run; Q4 blueprints tracked by Authentik; Q5 apply is a fixed step of the upgrade script.
- 2026-12-18, owner: yes; blueprints one at a time, each with validation and the post-update check; start after tonight's upgrade.
- Only `blueprints/custom/` is mounted; the README decision against mounting `blueprints/` keeps holding for the other files.
- One file for all prompt-stage validation lists (M2M lists are replaced whole).
- The old script stays as fallback until its blueprint survived one upgrade.

- 2026-12-19, build: the expression bodies first stayed with their scripts: the importer's serializer trims the trailing newline, so owning them in the blueprint would have flip-flopped with the scripts. Owner 2026-12-19: the scripts' text now has no trailing newline and the bodies live in `30-prompt-validation.yaml`; applied live (only change: the two stored bodies lost their trailing newline, no behaviour change). The scripts are fallback for these too.
- 2026-12-19, build: cause of the 2026.11 resets found: `default-brand.yaml` hashes its `!Env` values keyed with the secret key (new in 2026.11), so its hash changed, it was re-applied, and its `metaapplyblueprint` entries re-applied the authentication, password-change and user-settings flows. Same cascade after any secret key or `AUTHENTIK_DEFAULT_BRAND_ENABLED` change.
- 2026-12-19, build: the mount recreate of server + worker re-applied nothing (all 30 enabled instance hashes matched); forward auth down ~30 s.

## Build log 2026-12-19
| Step | Sandbox (reset DB: custom → stock → custom; live copy) | Live (apply, state diff, checks) |
|---|---|---|
| mount | worker sees the dir, write refused | recreate once, state SAME, post-update 46/46, canary OK |
| 1 flow titles | SAME / SAME | applied ~5 s, SAME, 47/47, canary OK |
| 2 password policies | SAME / SAME | SAME, 47/47, canary OK |
| 3+4 prompt validation | 1st try: expressions differ (newline) → stage lists only; SAME / SAME | SAME, 47/47, canary + wrong password OK |
| 5 flow hardening | SAME / SAME | SAME, 47/47, canary OK |
| 6 login one page | 1st validate: `user_fields` required → added; SAME / SAME | SAME, 47/47, canary + wrong password OK |
| 7 session TTL | SAME / SAME | SAME, 47/47, canary OK |
| apply-blueprints.sh | — | dry run 6 valid; apply 6, SAME, 6/6 |

## Open questions
- none: all answered 2026-12-18 (see Decisions)
