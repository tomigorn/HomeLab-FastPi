# Authentik

[Authentik](https://goauthentik.io/) identity provider for homelab login,
served at **https://sso.holy-grail.ch**. Built directly from the official
`docker-compose` (tag `2026.5.2`), with outbound transactional email via Brevo.
No inbound mail. Flows are configured in the Authentik web UI after first start;
applications added since then are declared as blueprints in `blueprints/` (see
[Blueprints](#blueprints)).

## Project status — last reviewed 2026-09-25

Read this first when picking the project back up. Detail lives in `SETUP.md`;
this is just where things stand.

### Working, and verified by test (not just configured)

| Area | State | How it was verified |
|---|---|---|
| IdP | live at `sso.holy-grail.ch`, 2026.5.2 | in daily use |
| Outbound mail (Brevo) | **working** | 2026-08-17: connected from `authentik-worker`, `EHLO 250`, STARTTLS offered, **SMTP AUTH succeeded**. No mail sent. |
| Brevo domain auth | in place | `brevo-code` TXT at root, DKIM at `brevo1._domainkey` + `brevo2._domainkey`, DMARC present. (`mail._domainkey` is Brevo's *old* selector and is empty — that is expected, not a fault. No root SPF: normal for Brevo's automatic flow, which uses its own return-path.) |
| Invite-only enrollment | **built and gated** | Invitation stage has `continue_flow_without_invitation=False`, so the flow refuses without a valid `itoken`. Stage order matches SETUP.md §3. |
| Mandatory MFA | enforced | TOTP at order 40; login flow forces TOTP setup on device-less accounts (`configure`); "Forgot password" refuses them (`deny`, TOTP/WebAuthn/recovery codes only, `scripts/flow-hardening.py`) |
| Login page | one page | username and password together, then 2FA (owner 2026-11-15): `scripts/login-one-page.py`, rollback `-e LOGIN_ONE_PAGE=rollback`; verify `scripts/canary-verify.sh` and `--wrong-password` (one neutral error, refused before 2FA) |
| Nextcloud SSO (OIDC) | **working end to end** | 2026-08-16: a real login provisioned `user_oidc` account with groups `cloud-users`, `cloud-admins`, `admin` — Nextcloud admin rights confirmed |

### Invite sign-up (walked end to end 2026-11-14)

A scripted browser (Playwright) walked the whole path with a throwaway account: invite link → warning → form → email-sent page → email link → "Continue to confirm this email address" → TOTP setup → logged in → avatar picker, about 15 s of flow time. Invitation consumed, user only in `streaming-users`, admin mail sent; test user deleted afterwards.

| Step | Page | Help link in footer | Help link in the page |
|---|---|---|---|
| 1 | warning (order 1) | yes | yes, checklist box |
| 2 | form (order 10) | yes | yes, "Need help?" box |
| 3 | "check your email" (order 30) | yes | no text field; the email has it |
| 4 | email link → confirm page (stock consent, guards against link scanners) | yes | no |
| 5 | TOTP setup (order 40) | yes | no text field |
| 6 | login (order 100) → redirect (order 110) → `https://avatars.holy-grail.ch/`, signed in | page navigates at once | yes, under the title |

Unique email: sign-up and the user settings refuse an address another account uses, with a neutral message and at most 10 checks per hour per account or client IP (expression policy `unique-email`, `scripts/unique-email.py`). Email links (sign-up, forgot password) expire after 10 min (`scripts/flow-hardening.py`).

Password check: every form with a password field (sign-up, change, forgot, first setup) is validated by the expression policy `password-check-vault-hint` (`scripts/password-vault-hint.py`). It runs `enrollment-password-policy` and adds a KeePassXC/Bitwarden tip to every failure; the password policies themselves are not bound.

Still unproven: the verification mail landing in a real inbox (the test read the email token from the DB).

Next time, start here:

1. Admin interface → **Directory → Invitations → Create**, flow `enrollment` (shown as "Enrollment Holy Grail"; its name was set by hand 2026-11-14, the slug and the title "Create your account" are unchanged), set an expiry.
2. Open the link: `https://sso.holy-grail.ch/if/flow/enrollment/?itoken=<token>`
   Opening it is safe — the warning stage at order 1 means nothing is consumed
   until **Continue** is pressed.
3. The person ends on the avatar picker, signed in.
4. New users are auto-added to `streaming-users` (and nothing else) by the
   enrollment user-write stage. Everything else is by hand (Directory → Groups → group → Users → Add existing user):
   `streaming-requesters` (Requests), `streaming-admins` (download apps, Jellyfin admin),
   `cloud-users` / `cloud-admins` (Nextcloud). See "Media groups" below.

Also outstanding, unrelated to invites: give Nextcloud's local `admin` account a
long random password and enable Nextcloud's own TOTP on it — it is the one login
that bypasses this IdP (see the Nextcloud project docs).

### Known issues

1. **The default `profile` scope also emits a `groups` claim** containing every
   authentik group, so group names such as `authentik Admins` and
   `streaming-users` leak into Nextcloud as Nextcloud groups. Harmless today —
   only the literal `admin` group grants rights, and access is still gated by the
   policy binding — but two mappings emitting the same claim name is fragile: if
   the default one ever wins the merge, `admin` disappears and admin rights are
   silently lost. Fix by setting `user_oidc`'s `--group-whitelist-regex` so
   Nextcloud only provisions `cloud-*` and `admin`.

## Stack

- `authentik-postgresql` — PostgreSQL 16 (data in the `database` named volume)
- `authentik-server` — web UI + API (ingress over `traefik_authentik`, shared only with Traefik; other apps cannot reach :9000)
- `authentik-worker` — background tasks, including sending email
- Admin UI + admin API (`authentik-admin` router in `Traefik/traefik/dynamic/sso.yml`) only from LAN/VPN (D-03); flows, user UI, OIDC and outposts stay public

No Redis (current Authentik does not require it). All `AUTHENTIK_*` / `PG_*`
config — including the email settings — is read from `.env` via `env_file`.

How it fits together:

```
Cloudflare (DNS + TLS) ──tunnel──> Traefik ──http──> authentik-server:9000
                                   (sso.holy-grail.ch, Cloudflare cert)
authentik-worker ──SMTP 587 (STARTTLS)──> Brevo ──> recipient inbox
```

> **Security note — Docker socket:** the worker mounts `/var/run/docker.sock`
> and runs as root. This is the upstream-vanilla default, used only to
> orchestrate Docker/Kubernetes *outposts*. A login-only install uses the
> embedded outpost and does not need it; to drop the attack surface, remove the
> `user: root` line and the docker.sock volume from the `worker` service.

## Web workers

Current setup (owner 2026-11-25): **2 gunicorn workers, `authentik-server` `mem_limit: 1536m`**.

| Setting | Where | Now | Why |
|---|---|---|---|
| `AUTHENTIK_WEB__WORKERS` | `.env` (+ `.env.example`) | `2` | docs: "Defaults to 2. A value below 2 workers is not recommended" ([config docs](https://docs.goauthentik.io/install-config/configuration/)); workers recycle after `AUTHENTIK_WEB__MAX_REQUESTS` (20000), a second one keeps answering meanwhile |
| `AUTHENTIK_WEB__THREADS` | not set | default `4` | per worker |
| `AUTHENTIK_WEB__MAX_REQUESTS` | `.env` (+ `.env.example`) | `20000` (since 2026-12-01) | default `1000` recycled a worker ~13×/day, each recycle swapped ~175 MB back in (80–265 pages/s bursts): [docs/swap-2026-12.md](docs/swap-2026-12.md) |
| `mem_limit` of `server` | `docker-compose.yaml` | `1536m` | 2 workers peaked at 1014 MB RAM of the old 1 GB limit |

Measured 14 days each (fastpi `~/notes/docs/claude/authentik-workers-comparison.md`, baseline `~/notes/docs/claude/reports/archive/2026-11-10/authentik-workers-baseline.md`):

| | 1 worker (10-27 → 11-10) | 2 workers (11-10 → 11-24) |
|---|---|---|
| RAM mean / max | 447 / 850 MB | 560 / 1014 MB |
| SSO page p50 / p95 | 0.060 / 0.29 s | 0.064 / 0.30 s |

Change the worker count (restarts the SSO: owner's yes first):

1. `.env`: `AUTHENTIK_WEB__WORKERS=<n>`; keep `mem_limit` ≥ ~500 MB RAM per worker + 500 MB (1 → `1g`, 2 → `1536m`, 3 → `2g`), and check fastpi's free RAM (Grafana `fastpi-resources`).
2. `SERVICES=server bash ~/Projects/Docker/_global/scripts/update-project.sh ~/Projects/Docker/Authentik recreate`
3. Verify: `docker inspect authentik-server --format '{{.HostConfig.Memory}}'`, `bash scripts/canary-verify.sh`, `docker logs traefik --since 5m`.
4. Watch the row "Authentik workers" in Grafana `fastpi-resources` for a week.

## Upgrade to 2026.11 (live since 2026-12-19 03:38; two earlier tries rolled back)

Live is 2026.11.1 (third try 2026-12-19 03:31, owner's OK: migrations `applied`, the 4 customization scripts restored the 3 resets, post-update 46/46, canary login + MFA, owner accounts kept password + TOTP). No 2026.10 exists, so 2026.8 → 2026.11 is the sequential path ([release notes](https://docs.goauthentik.io/releases/2026.11/)).

| Topic | State |
|---|---|
| Base URL (now required) | already set: `AUTHENTIK_WEB__BASE_URL`, copied into System → Settings on upgrade (seen: `https://sso.holy-grail.ch`) |
| Passwords → password devices | migrated fine: every user with a password got one device, owner accounts kept password + TOTP |
| Tenant settings | moved to `authentik.admin.models.SystemSettings` (avatars, footer links, event retention kept); post-update check reads either |
| Reset by the upgrade (why rolled back) | `default-authentication-flow` title back to "Welcome to authentik!"; `default-password-change-prompt` bound to `default-password-change-password-policy` (min 8) instead of `password-check-vault-hint`; `default-user-settings` lost `unique-email` |
| Second try (2026-12-19 02:30) | rolled back by a false negative: 2026.11.1 was up, migrated and healthy, but `docker logs | grep -q 'migrations completed'` under `set -o pipefail` returns 141 (SIGPIPE) when the match comes early. Now `scripts/migration-state.py` (`ak migrate --check --plan`, read-only) decides. `authentik.vpn-tiles-hosts` failed only because `node` (fnm) was not on the systemd PATH; the script now adds it |
| Rehearsal 2026-12-19 | throwaway sandbox from the 02:30 dump on 2026.11.1: 32 migrations pending → applied, check says `applied`, dry run shows the 3 resets + stock policy, applied once, second dry run 0 |
| Passwords in scripts | `scripts/password_compat.py` (prepended to `canary-create.sh`, `provision-admin-account.py`): `PasswordDevice.set_password` on 2026.11, `user.set_password` on 2026.8 |
| Reset customizations | `flow-titles.py`, `password-vault-hint.py`, `password-policies.py`, `unique-email.py` re-apply them; `-e DRY_RUN=1` prints `WOULD` lines only. Rehearsed on a throwaway copy of the migrated DB: 4 changes, then post-update values all back, second run 0 changes |

Backups: `backups/authentik-db-2026-12-18-pre-2026.11.1.dump` (restored), `…-post-2026.11.1-failed.dump` (the migrated DB).

### Night run (`scripts/upgrade-2026.11.sh`)

| Step | Fails → |
|---|---|
| Preflight: live tag 2026.8.x, images 2026.11.1 + 2026.8.7 pulled, RAM ≥ 700 MB available, disk ≥ 5 GB free, Telegram path, start 02:00–02:50 (`--now` skips) | not started, Telegram |
| Pre-check: canary login + MFA + specs forward auth, OIDC discovery, post-update check baseline, owner accounts password + TOTP | not started, Telegram |
| Maintenance silence 1 h, pg_dump + throwaway restore (equal counts) + files tar | not started, Telegram |
| `.env` → 2026.11.1, `up -d server worker`, ready, then up to 5 min for `migration-state.py` = `applied` (also a pre-check on 2026.8) | rollback |
| The 4 customization scripts, after 180 s a dry run (re-applied once if the worker's blueprints reset them) | rollback |
| Post-update check (no failure beyond the baseline), canary, OIDC, owner accounts | rollback |

Rollback: stop server + worker, restore the dump, `.env` → **2026.8.7** (same migrations as 2026.8.6, carries the security fixes), up, canary + post-update check; Telegram 🟠. Rollback fails: Telegram 🔴 through `oob-alert.sh` (direct, not through Traefik). Success: Telegram ✅.

```bash
# fastpi, ~/Projects/Docker/Authentik:
scripts/upgrade-2026.11.sh --dry-run                 # read-only steps + plan
scripts/migration-state.py authentik-worker          # applied / pending <n> / error (read-only)
systemctl list-timers authentik-upgrade-night.timer  # scheduled?
sudo systemctl stop authentik-upgrade-night.timer    # cancel tonight's run
tail -f ~/.cache/claude-work/edge-cutover/night-log.md
journalctl -u authentik-upgrade-night.service        # after the run
```
Scheduled with `sudo systemd-run --unit=authentik-upgrade-night --on-calendar='2026-12-19 02:30:00 Europe/Zurich' --property=User=pi … scripts/upgrade-2026.11.sh --run` (transient, gone after it ran or a reboot).

## First-time setup

1. **Shared proxy network** (once, if it does not already exist):
   ```bash
   docker network create --subnet 172.24.0.0/16 traefik_proxy
   ```

2. **Cloudflare Tunnel** — Zero Trust → Networks → Tunnels → your tunnel →
   Public Hostnames: add `sso.holy-grail.ch` → `https://192.168.1.2:443` with
   **No TLS Verify** (unless a `*.holy-grail.ch` wildcard already routes to
   Traefik). Cloudflare creates the DNS record automatically. The public TLS
   certificate for `sso.holy-grail.ch` is issued by Traefik via the Cloudflare
   DNS-01 resolver (see `Docker/Traefik/traefik/dynamic/sso.yml`).

3. **Brevo (email)** — create a free Brevo account, then:
   - **Authenticate the domain (automatic — recommended):** Brevo → *Senders,
     Domains & Dedicated IPs → Domains* → add `holy-grail.ch` → choose
     **"Authenticate the domain automatically"** → Continue. In the pop-up, Brevo
     detects the DNS provider (Cloudflare); **log in to Cloudflare and click
     Allow/Authorize** — Brevo then **creates the DNS records itself** (Brevo
     code, DKIM, DMARC). No manual copy-paste. Re-check via *View Configuration →
     Authenticate this email domain* (can take up to ~48h, usually minutes).
     *(Manual fallback: if it can't auto-detect, Brevo lists the records to add by
     hand under Cloudflare → DNS → Records.)*
   - **SMTP key:** Brevo → *SMTP & API → SMTP* → copy the **Login** and generate
     an **SMTP key**; these become `AUTHENTIK_EMAIL__USERNAME` (`.env`) and
     `secrets/email_password`.
   - Any equivalent provider (Resend, MailerSend, Scaleway TEM…) works — just
     change `AUTHENTIK_EMAIL__*`.

4. **Config and secrets** — `.env` holds only non-secret config; secrets are files in `secrets/` (compose `secrets:`, read as `POSTGRES_PASSWORD_FILE` and Authentik `file:///run/secrets/…` values):
   ```bash
   cp .env.example .env    # fill in AUTHENTIK_EMAIL__USERNAME
   umask 077; mkdir -p secrets
   openssl rand -base64 36 | tr -d '\n' > secrets/pg_pass
   openssl rand -base64 60 | tr -d '\n' > secrets/secret_key
   printf %s '<Brevo SMTP key>' > secrets/email_password
   sudo chown 70:65019 secrets/pg_pass && sudo chmod 0440 secrets/pg_pass
   sudo chown 65019:65019 secrets/secret_key secrets/email_password && sudo chmod 0400 secrets/secret_key secrets/email_password
   ```
   An unreadable file silently becomes an empty value in Authentik: check `docker logs authentik-server | grep "Failed to read config"` after a change.

5. **Start it:**
   ```bash
   docker compose up -d
   ```

6. **Create the admin** — browse to
   `https://sso.holy-grail.ch/if/flow/initial-setup/` and set the password for
   the `akadmin` user (the default superuser). **akadmin is deactivated since 2026-11-14** (owner: no second superuser with an unchecked password reachable from the internet); the admin account is `tomigorn-admin`. Emergency admin login on fastpi: `docker compose exec server ak create_recovery_key 1 tomigorn-admin` (one-time link, 1 year → use 1).

7. **Verify email** — in the Authentik admin UI, edit the built-in email stage
   (or trigger a password-reset / enrollment flow) and confirm a message
   arrives. Configure flows for email-address confirmation, password reset, and
   registration links from there.

## Blueprints

### Custom blueprints (`blueprints/custom/`, mounted, since 2026-12-19)

Our customizations an upgrade can reset live as blueprints (spec `docs/specs/authentik-blueprints.md`). Only `blueprints/custom/` is mounted (read-only, server + worker); the worker applies a new or changed file there within seconds, so **an edit there is a live SSO change**.

| File | Owns | Fallback script (retired after one upgrade survived) |
|---|---|---|
| `10-flow-titles.yaml` | titles of 3 sign-in flows | `flow-titles.py` |
| `20-password-policies.yaml` | both password policies: 15+, HIBP, zxcvbn ≥ 2, static rules | `password-policies.py` |
| `30-prompt-validation.yaml` | 2 expression policies (vault hint, unique email) + full `validation_policies` of 5 prompt stages | `password-vault-hint.py`, `unique-email.py` (fallback; same policy text, no trailing newline) |
| `50-flow-hardening.yaml` | recovery MFA deny + device classes, email links 10 min, a password reset never re-activates a disabled account | `flow-hardening.py` |
| `60-login-one-page.yaml` | password field on the identification page | `login-one-page.py` (rollback: remove the file, then `-e LOGIN_ONE_PAGE=rollback`) |
| `70-session-ttl.yaml` | login stage 1 day / +29 days | `session-ttl.sh` (proxy TTLs stay there) |

```bash
# fastpi, ~/Projects/Docker/Authentik:
scripts/blueprints-validate.sh <draft.yaml>   # before a file lands in custom/: validate() in a rolled-back transaction
scripts/apply-blueprints.sh --dry-run         # validate every custom file, apply nothing
bash ../_global/scripts/post-update-check.sh Authentik   # authentik.blueprints n/n + the object checks
```

Why an upgrade resets them: `default/default-brand.yaml` hashes its `!Env` values keyed with the secret key (2026.11); a changed hash re-applies it, and its `metaapplyblueprint` entries re-apply the authentication, password-change and user-settings flows (titles, min 8, stage bindings). Our unchanged files keep their hash and are not re-applied by themselves.

### After every upgrade

A fixed step of every upgrade script, after the new version is up and migrated: `scripts/apply-blueprints.sh` (waits until every enabled stock instance is applied at its file's hash, applies `custom/*.yaml` in name order, checks n/n), then the post-update check and `scripts/canary-verify.sh`. Until a blueprint survived one upgrade, also run its fallback script (`-e DRY_RUN=1` first); then remove the script, its test and its runbook line.

### Other blueprints (unmounted)

The other files in `blueprints/` are **not** auto-applied. Apply one by hand:

```bash
docker cp blueprints/<name>.yaml authentik-server:/blueprints/<name>.yaml
docker exec -i authentik-server ak apply_blueprint <name>.yaml
```

`ak apply_blueprint` takes a path relative to `/blueprints`, not an absolute
one. Applying is idempotent, so re-running after an edit is safe.

> **The copied files are ephemeral — this bites on upgrade.** `docker-compose.yaml`
> mounts only `./data` and `./custom-templates`; `./blueprints` is **not** bind-mounted.
> A `docker cp` writes into the server container's writable layer, so **every file
> copied there is destroyed by `docker compose up -d --force-recreate` or any image
> bump** — including the Authentik upgrade this config was cleared for. The applied
> *state* survives, because it lives in Postgres; only the source files vanish.
> After any recreate, re-copy them. They are also absent from `authentik-worker`.
>
> Deliberately not bind-mounted (only `custom/` is): the worker runs `blueprints_discovery` hourly
> (`19 * * * *`), and `check_blueprint_v1_file()` auto-creates an enabled
> `BlueprintInstance` for any YAML it finds under `/blueprints`. Mounting the
> directory would turn these files into continuously-enforced config that silently
> overwrites changes made in the web UI — which is where most of this instance's
> config is actually managed. Manual application is the deliberate choice.

Blueprints hold **no secrets**: `client_id`/`client_secret` are generated by
Authentik on first apply and read back from the provider, never written here.

- **`enrollment-invite-warning.yaml`** — the order-1 warning page described above.

- **`enrollment-redirect-avatars.yaml`** — built-in Redirect stage (static, `https://avatars.holy-grail.ch/`) bound last (order 110), after the login stage, so a new user lands signed in on the avatar picker.

- **`enrollment-defaults-and-notify.yaml`** — two things that make an invited
  account usable and visible. It sets the enrollment user-write stage's
  `create_users_group` to **`streaming-users`** (previously unset, so an invited
  person finished sign-up and landed in *no* groups, seeing a working login with
  nothing behind it and no error explaining why), and it adds an
  `EventMatcherPolicy` + `NotificationRule` that emails the members of
  `authentik Admins` whenever a user object is created.

  Two traps recorded in that file: the matcher's **`app` field must stay null** —
  it looks like a model app-label and the API even offers `authentik.core` as a
  choice, but `passes_app()` compares it to `Event.app`, which is the *source
  module path* of whatever emitted the event, so setting it matches nothing and
  the rule simply never fires, with no error to notice. And the mail is triggered
  at account **creation** (the user-write stage), so it means "somebody redeemed
  an invite and submitted the form", not "they finished TOTP".

- **`nextcloud-oidc.yaml`** — Nextcloud SSO. Creates the `cloud-users` and
  `cloud-admins` groups, a `Nextcloud Profile` scope mapping, the OAuth2/OIDC
  provider and its application. Access control is the two policy bindings at the
  bottom of the file: only members of those groups can obtain a token, so a
  non-member is refused before Nextcloud ever sees them. `cloud-admins` members
  additionally get Nextcloud administrator rights, because the scope mapping adds
  Nextcloud's hard-coded `admin` group to the `groups` claim.

  Two things that are easy to get wrong: `grant_types` **must** be set (the UI
  wizard fills it in, a blueprint does not, and an empty list makes Authentik
  reject every authorization request as malformed), and scope mappings must be
  looked up by `name` rather than `scope_name` (two mappings share the scope
  name `email`).

### Resolved 2026-09-25 — `ak_groups` deprecation (was an upgrade blocker)

`nextcloud-oidc.yaml`'s scope mapping used `request.user.ak_groups`, deprecated
by authentik in favour of `request.user.groups`. Both calls were swapped and the
blueprint re-applied, so **upgrading authentik is no longer blocked by this.**

It was worth fixing early because of *how* it would have broken. Once authentik
removes the attribute the expression raises, the `groups` claim comes back
**empty**, login keeps working, and every user silently loses Nextcloud admin
rights and group membership — a quiet permissions regression, far worse to
diagnose than a loud failure.

Worth knowing: `user.groups` is authentik's own M2M to
`authentik.core.models.Group`, **not** Django's `contrib.auth` group relation,
despite the name — confirmed before the swap, since getting that wrong would
have produced exactly the silent empty claim described above. Output was
captured before and after and is identical.

Verify at any time that a `cloud-admins` member resolves to all three groups:

```bash
docker exec -i authentik-server ak shell -c "
from authentik.core.models import User
from authentik.providers.oauth2.models import ScopeMapping
print(ScopeMapping.objects.get(name='Nextcloud Profile').evaluate(
    user=User.objects.get(username='akadmin'), request=None))"
# expected: {'name': ..., 'groups': ['cloud-users', 'cloud-admins', 'admin']}
```

Editor note: the blueprint pins a deliberately loose local schema
(`blueprints/blueprint.schema.json`) via a modeline. Authentik's published schema
describes the resolved API shape and rejects its own `!Find`/`!KeyOf` tags; with
no schema at all, editors auto-match an unrelated one. `yaml.customTags` in
`~/.vscode/settings.json` silences the tag warnings.

### Invitation stage order — warn before the link is consumed (2026-09-25)

`InvitationStageView.dispatch()` deletes a `single_use` invitation the moment the
stage is *reached*. There is no consume-on-completion option — the same stage both
validates and consumes — so whichever stage runs first decides when the link dies.

Originally the invitation stage was first (order 5), so the invite was consumed
as soon as the flow reached that stage — before the recipient typed anything. An
accidental reload, or a link scanner that renders JavaScript (Safe Links-style
detonation), was enough, and the person was left with "Invalid invite/invite not
found".

Be precise about the mechanism, because an earlier version of this file was not:
the invite URL `/if/flow/enrollment/?itoken=…` is served by `FlowInterfaceView`,
which returns only a static JS shell and **does not touch the flow executor**. The
invitation is consumed by the browser's subsequent call to
`/api/v3/flows/executor/enrollment/?query=itoken=…`. So a plain link *prefetcher*
that only fetches the HTML does **not** burn the invite — every `invitation_used`
event on this instance has the executor path, never `/if/flow/`. The original
"measured 1 → 0 on a single curl" was a `curl` against the executor API directly,
which is not what a prefetcher does.

The fix is a static, display-only prompt stage at **order 1**, ahead of the
invitation stage, declared in `blueprints/enrollment-invite-warning.yaml`. It
tells the recipient the link is one-time and lists what to have ready (username,
a reachable email address, a 15-character password, an authenticator app). Nothing
is consumed until they press **Continue**.

    1   enrollment-invite-warning   (alert_warning + static, display only)
    5   enrollment-invitation       (validates + consumes)
    10  credentials prompt
    20  user-write (inactive)
    30  email verify
    40  TOTP setup
    100 login
    110 redirect to https://avatars.holy-grail.ch/  (enrollment-redirect-avatars.yaml)

Verified end to end:

| Step | Challenge returned | Invitation |
|---|---|---|
| Open the invite link (GET) | `invite_one_time_warning`, `invite_checklist` | **intact** |
| Press Continue (POST) | `username`, `name`, `password`, `email`, `password_repeat` | **consumed** |

Two things worth knowing when reading the audit log or changing this:

- **The `invitation_used` event is recorded with method `GET`.** That is not the
  link being opened — after the Continue POST the frontend fetches the next
  challenge with a GET, and the non-interactive invitation stage executes during
  that fetch. Do not read a `GET` in the event log as proof the link was consumed
  on open; check what preceded it.
- **An uninvited visitor sees the warning page before being refused**, since the
  invitation stage now runs one step later. They are still stopped before the
  signup form, so the credentials prompt and its HaveIBeenPwned password policy
  stay invite-only, and `invite.fixed_data` prefill still works because the
  invitation stage remains ahead of the credentials prompt.

To revert to consuming on open, delete the order-1 binding:

```bash
docker exec -i authentik-server ak shell -c "
from authentik.flows.models import Flow, FlowStageBinding
FlowStageBinding.objects.filter(target=Flow.objects.get(slug='enrollment'),
                                order=1).delete()"
```

### Closed, unresolved — Audiobookshelf OIDC "login twice" (2026-09-25)

Recorded because it cost a long investigation, not because it is open. Do not
re-chase it unless it happens to a **new invitee on a cold login**.

Symptom: first "Login with Holy Grail" returned to Audiobookshelf logged out; a
second click worked immediately without re-authenticating at authentik.

It did **not reproduce**. A deliberate re-test — account deleted from both
authentik and Audiobookshelf, enrolled fresh, then logged in — auto-registered a
brand-new account and logged in on the **first** click in 4.1 seconds.

Two hypotheses, both unconfirmed:

1. `auth_cb` expiry. Audiobookshelf sets that cookie with `maxAge: TWO_MINUTES`
   (`Auth.js`, `paramsToCookies`) before redirecting to the IdP, and returns a
   bare `400 "No callback or already expired"` if it is gone at callback time.
   A first login means typing a password *and* a TOTP code, which can exceed two
   minutes. The second attempt is fast because authentik already has a session.
   The constant is hardcoded — not configurable.
2. **Most likely:** stale browser cookies. The failure happened minutes after the
   old June `testuser` was deleted out from under an open Audiobookshelf tab. The
   browser still held a `refresh_token` cookie for a user that no longer existed,
   `/auth/refresh` 401'd (`Failed to refresh token`), and the client fell back to
   the login page. Clicking again replaced the cookies. If so it was collateral
   from the deletion, not a defect, and invitees arriving clean never hit it.

Ruled out along the way: stale `auth_method` (overwritten unconditionally on every
login start), first-login auto-registration (proven fine by the re-test), and a
missing `X-Forwarded-Proto` (the logged `redirect_uri` is correctly `https://`).

Note for any future dig: two of the three failure paths (`No callback or already
expired`, `No session`) write **no log line at all**, which is why the original
failure left no trace. Only the passport-error path logs, and it redirects to
`/login?error=...`.

## Login lifetime

| Layer | Value | Set by |
|---|---|---|
| Login (stage `default-authentication-login`) | 1 day; 30 days when "stay signed in" is ticked (`session_duration days=1`, `remember_me_offset days=29`) | `scripts/session-ttl.sh apply` (since 2026-10-23; before: until the browser closed) |
| Forward-auth apps (all proxy providers) | 24 h, renewed silently while the login lives | same script; new providers get it from the `provision-*.py` proxy helpers (test `ProxyValidityTest`) |
| Music (`music-proxy`) | 1 h (owner 2026-11-30, D5): someone removed from `music-users` loses the web UI, and with it Finamp Quick Connect approvals, within 1 h; re-login is silent while the login lives | `SHORT` in `session-ttl.sh`, `provision-music-sso.py`; check: outpost cookie `authentik_proxy_*` on music.holy-grail.ch expires in 1 h |
| OIDC apps | access 5 min–1 h, refresh 30 days (provider defaults) | provisioning scripts |
| AI chat (`ai`, `ai-login`) | 14 days everywhere, code again every 14 days per device | [AI chat: MFA and sessions](#ai-chat-mfa-and-sessions) |

`scripts/app-cache-on-group-change.sh` (timer `systemd/authentik-app-cache.timer`, every minute, installed in `/etc/systemd/system/`) — Authentik caches each user's dashboard app list for 24 h and clears it only on a save, not when group members change (adding a user to a group left their new apps hidden). The script fingerprints memberships + group hierarchy and deletes only the cached app lists when that changes; `--force` clears now. Access itself was never affected (policy results cache 5 min). Install: `sudo install -m 644 systemd/authentik-app-cache.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now authentik-app-cache.timer`.

`scripts/canary-verify.sh [<app-url> <text>]` — real login + MFA as the canary (a normal user, no groups); with the two arguments it also opens that forward-auth app and expects the text, e.g. `canary-verify.sh https://specs.holy-grail.ch/ "Holy Grail · Machines"`. An admin-only app ends at the authorize page (APP_FAIL), which is the expected result for the canary. A TOTP code is never sent twice: the last one used is in `~/.local/state/canary-totp-counter` (shared with claude-config `tools/browser/shot.sh`); a second run in the same 30 s waits for the next code.

`scripts/session-ttl.sh status|apply|rollback` — `apply` saves the old values to `backups/session-ttl-before.json` (only if that file does not exist yet: move an old one aside first), then verifies a real login + MFA with the canary (which now answers "stay signed in") and rolls back on failure.

## Accounts with an end date

Guest accounts can disable themselves: user attribute `expires_on` (`YYYY-MM-DD`), checked every night at 22:20 (`systemd/authentik-account-expiry.timer`). A due account is set inactive, never deleted; Authentik ends its sessions. Telegram message per disabled account and on failure. Superusers, `akadmin` and `tomigorn` are never touched. (Authentik's own version of this needs an Enterprise licence.)

```bash
# fastpi, ~/Projects/Docker/Authentik:
scripts/account-expiry.sh status                            # end dates of accounts and open invites
scripts/account-expiry.sh set <username> <date|none>
scripts/account-expiry.sh set-invite <invite> <date|none>   # whoever signs up with it gets the date
scripts/account-expiry.sh run --dry-run                     # who would be disabled now
```

- Re-enable: set a later date or `none` first, then Directory → Users → Activate; with the old date the next run disables the account again.
- Install: `sudo install -m 644 systemd/authentik-account-expiry.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now authentik-account-expiry.timer`; completion: `ln -s "$PWD/completions/account-expiry.sh.fish" ~/.config/fish/completions/`.
- Tests: `python3 scripts/test_account_expiry.py`.

## AI chat: MFA and sessions

Apps `ai` (forward auth) and `ai-login` (Open WebUI OIDC) have their own flows, so no other app's login changes (spec `docs/specs/ai-mfa-sessions.md`, 2026-12-14).

| Part | Value |
|---|---|
| `ai-authentication` (provider authentication flow) | identification + password stages of the default login, code by `ai-mfa-validation`, login stage `ai-authentication-login`: 14 days, no "stay signed in" |
| `ai-authorization` (provider authorization flow) | `ai-mfa-validation` again: someone signed in on another app gives a code on the first AI visit, then not for 14 days in that browser (`authentik_mfa` cookie, bound to the stage) |
| `ai-mfa-validation` | app / passkey / recovery codes; no authenticator → set up the app (TOTP only, kept from the `auth.holy-grail.ch` time; all AI logins are on `sso.holy-grail.ch` since 2026-12-14) |
| Lifetimes | `ai-proxy` 14 days, `ai-login` refresh 14 days, Open WebUI `JWT_EXPIRES_IN` 14 days (owner 2026-12-25; was 7 days, before 12 h) |
| Lockout | `homelab-brute-force-lockout` bound to `ai-authentication` too (not `ai-authorization`, see Lockout note); refused codes count like wrong passwords |
| Score give-back | `ai-authorization` order 20: policy `ai-reputation-restore` gives the code page's point back after an accepted code, never above 0 (Lockout note) |

```
scripts/ai-mfa.sh status | apply | rollback   # apply: DB dump + backups/ai-mfa-before.json first, then canary login check, auto-rollback
node scripts/ai-mfa-browser-test.cjs login|fromother|wrong|enrol   # canary in ai-users, enabled; direct path
scripts/canary-totp.sh remove|restore|list     # canary's own TOTP (restore = the one canary-verify.sh needs)
```

Cookies seen in the browser (2026-12-14):

| Cookie | Secure | HttpOnly | SameSite | Lifetime |
|---|---|---|---|---|
| `authentik_session` (sso host) | ✅ | ✅ | None | 14 days after an AI login |
| `authentik_proxy_*` (ai) | ✅ | ✅ | Lax | 14 days |
| `token`, `oauth_session_id`, `oauth_id_token` (ai, Open WebUI) | ✅ | ✅ | Lax | 14 days |
| `authentik_mfa`, `authentik_device` (sso host) | ❌ upstream, signed | ❌ | Lax | 14 days / 30 days |

Fixed 2026-12-14: on `auth.holy-grail.ch` the login page's logo and icon (`/files/media/public/…`, Authentik 2026.8 path) were missing from router `auth-direct`, so `auth-direct-home` redirected them to the AI → forward auth → a second `/application/o/authorize/` in the same session, which replaced the open flow ("No compatible device class allowed" after setting up the app). Now `` PathPrefix(`/files/media/public/`) `` in `Traefik/traefik/dynamic/auth-direct.yml`; `ai-mfa-browser-test.cjs` fails on any redirected `/files/` asset (`ASSET_REDIRECT`). After setup the AI asks one more code (no `authentik_mfa` cookie after a setup, upstream).

Lockout note: the score sums IP **or** username, so 5 refused codes from one IP block every user from that IP for 24 h. At home this is per device: AdGuard points `*.holy-grail.ch` to fastpi, so Authentik sees the LAN address. Only a hairpin login (device not on AdGuard DNS) shows the home WAN IP, shared by everyone. Kept as is (2026-12-14): per-IP counting is what stops password spraying, CrowdSec never bans the home IP (allowlist `home`). Picking a method on the code page costs 1 point ("Empty response", upstream UI), a login gives it back. Clear a test's rows: `Reputation.objects.filter(identifier="canary-test", score__lt=0).delete()` in `ak shell`. Fix 2026-12-16: removed from `ai-authorization` (owner yes): there the user is known, so the score also summed the username over every IP, and each AI code re-check while signed in elsewhere costs 1 point that no login stage gives back; after ~5 re-checks in 24 h every fresh AI login (private tab, new device) ended in "Permission denied". The lockout stays on `ai-authentication` and the normal login (IP check); a re-check needs an existing session plus a TOTP code, and CrowdSec bans after 6 refused codes. Give-back 2026-12-16 (owner yes): the code page still takes 1 point per re-check (picking a method = "Empty response"), so `ai-authorization` order 20 has expression policy `ai-reputation-restore` (bound to deny stage `ai-reputation-restore`, evaluated when reached, always false so the stage never runs): after an accepted code it adds +1 to that IP + username row while it is below 0. Wrong codes keep counting. Test: 6 `fromother` re-checks from one IP → that row stays 0 (was −1 each); `wrong` → −3; `lockout-engage-test.sh` → denied at −5 on `ai-authentication` and the default login.

CrowdSec also reads Authentik's log (2026-12-14): 6 failed logins or codes from one IP in ~2 min → 4 h ban on every public route (CrowdSec README "Failed SSO logins").

## Impossible travel and new-country alert

Login is open worldwide (owner 2026-12-14). Spec `docs/specs/sso-direct.md`.

| Part | Value |
|---|---|
| Check | GeoIP policy `sso-impossible-travel`: `check_impossible_travel`, last 5 logins, 1000 km per hour since each (fixed upstream) + `distance_tolerance_km` 200 |
| Where | deny stage `sso-impossible-travel-deny`: `default-authentication-flow` and `ai-authentication` order 25 (after the password, before the code), `ai-authorization` order 5 |
| Skipped | LAN and VPN (no GeoIP entry), users with no geo-located login among their last 5, members of group `sso-travel-exempt` (policy `sso-impossible-travel-skip`) |
| User sees | "Sign-in blocked: this sign-in comes from too far away from your last one to be a real trip. Travelling? Connect to the Holy Grail VPN …" |
| Alert | rule `sso-login-new-country`: a login from a country the user never logged in from (within the event retention, now 90 days: a country not seen for 90 days alerts again) → transport `sso-alertmanager` → Alertmanager `SsoLoginNewCountry` → Telegram + email at once, never muted; a brand-new account's first login is not alerted; canary → 🧪 test chat |
| Alert (blocked) | rule `sso-login-blocked-travel`: the deny stage logs nothing itself, so policy `sso-impossible-travel-notify` (bound to the deny stage, always passes, errors swallowed so the check never fails open) writes event `custom_sso_login_blocked_travel` when the check would deny → same transport → Alertmanager `SsoLoginBlockedTravel` (severity `high`, 🔴): user + country, no IP → Telegram + email at once, never muted; canary → 🧪 test chat. Test: insert a fake JP `login` event (`Event(action="login", user=…, context={"geo": …})`, not `Event.new`, which prefixes `custom_`), then a real CH login from outside (`gluetun_mouse` exit) → exactly one alert; the fake event also fires one `SsoLoginNewCountry`. Clean up: delete both events, `Reputation` of `canary-test`, resolve the alerts (POST with `endsAt` in the past), `canary-disable.sh` |
| GeoIP data | GeoLite2 City/ASN bundled in the Authentik image (`/geoip`), updated with the image; no MaxMind account |
| Network | worker on `alertmanager-ingest` (10.24.45.3, internal, defined in `grafana/docker-compose.yaml`): that network must exist before the worker starts |

Traveller blocked: VPN first; or wait (the check allows 1000 km per hour since the last login); or the admin adds them to `sso-travel-exempt` (Admin → Directory → Groups) for the trip and removes them afterwards.

```
scripts/sso-geo-policy.sh status | apply | rollback   # apply: DB dump, canary login check, auto-rollback; rollback deletes only its own objects
```

Traps (2026.8 source): the GeoIP policy fails when the client IP has no GeoIP entry and when none of the last logins has one (both would lock out LAN-only users, hence the skip policy); `impossible_tolerance_km` is not read, `distance_tolerance_km` is used for both checks; stage-binding policies only skip a stage, so the deny needs its own deny stage.

`export-config.sh` (config snapshot `authentik-config-export.yaml`, manual, SETUP.md "Config snapshot to git"): nothing is written inside the container any more (a root-owned `/tmp/sanitize-export.py` from `docker cp` made the old `rm` fail, no export from 2026-10-17 to 2026-12-14); raw export → private host temp file → `sanitize-export.py` via `python3 -c` on stdin → guards → file. Gitleaks flags the UUID references (`signing_key`, `authentication_flow`) as false positives.

## Event retention

Events (logins, app opens, failures: username, IP, time) are kept **90 days** (was 365; review 2026-12-14 #9, owner 2026-12-16). Authentik stores each event's expiry when it is written, so `apply` also shortens the existing ones; the worker's cleanup deletes them. Old value: `backups/event-retention-before-2026-12-16.json`, DB dump before: `backups/authentik-db-2026-12-16-pre-event-retention-90.dump`.

```bash
sudo docker compose exec -T -e MODE=status server ak shell < scripts/event-retention.py   # STATUS days=90 … expires_beyond_90d=0
sudo docker compose exec -T -e MODE=apply server ak shell < scripts/event-retention.py    # rollback: MODE=rollback (365 for new events)
```

## Admin SSO (homelab-admins)

Nine admin tools sit behind Authentik: Traefik dashboard, Grafana, Portainer,
AdGuard Home, wg-easy, Home Assistant, Claude mockups and the two qBittorrent/VPN status pages. Access to each is an Authentik
Application group binding to `homelab-admins` (an application with a binding is
denied to everyone the bindings don't pass). All nine hostnames are reachable from
LAN and VPN only, via the `local-networks@file` Traefik middleware. The whole
setup is config as code in `scripts/provision-admin-sso.py`; the design is in
`docs/superpowers/specs/2026-10-18-homelab-admin-sso-design.md`.

**SSO only (2026-10-19).** No web UI accepts a username/password login over the
network (internet, LAN or VPN); the old break-glass logins are gone (plan
`docs/superpowers/plans/2026-10-19-sso-only-batch-a.md`, evidence in
`docs/superpowers/specs/2026-10-19-sso-only-inventory.md`). When Authentik is down,
recovery happens from a **server shell only**: flip an env flag and recreate, run a
CLI reset, or open an ssh tunnel to a port bound to 127.0.0.1. Remote shell without
the VPN: the Cloudflare SSH tunnel (see `WireguardVPN/README.md`). Machine access
(API keys, service-account tokens, agents, scrapers) is unaffected.

| Tool | URL | Method | Shell recovery |
|---|---|---|---|
| Traefik dashboard | https://traefik.holy-grail.ch | forward auth (`authentik@file`) | none over the network (basicAuth router removed 2026-10-19). Shell: `docker logs traefik`, the access log, or drop a temporary router file into `Traefik/traefik/dynamic/` (watched, no restart) |
| Grafana | https://grafana.holy-grail.ch | native generic OAuth (role `GrafanaAdmin` from groups) | login form + Basic auth disabled, port `127.0.0.1:3001`. Shell: set `GF_AUTH_DISABLE_LOGIN_FORM=false` in `grafana/docker-compose.yaml`, `docker compose up -d`, `ssh -L 3001:127.0.0.1:3001 fastpi`, log in at `http://localhost:3001/login?disableAutoLogin=true`, set it back; lost password: `docker exec grafana grafana cli admin reset-admin-password <pw>` |
| Portainer | https://portainer.holy-grail.ch | native OAuth (CE "Custom"; user `jane` pre-created as admin, auto-provisioning off) | `POST /api/auth` refused by Traefik (router `portainer-password-login-block`), port `127.0.0.1:9443`. Shell: `ssh -L 9443:127.0.0.1:9443 fastpi`, then `https://localhost:9443/#!/internal-auth` as the initial admin; lost password: stop the container, `docker run --rm -v docker_portainer_data:/data portainer/helper-reset-password` |
| AdGuard Home | https://adguard.holy-grail.ch | forward auth; Authentik injects HTTP Basic for AdGuard user `authentik-proxy` (middleware `authentik-basic@file`; credentials in `homelab-admins` group attributes `adguard_username` / `adguard_password`) | no human user (only `authentik-proxy`). Shell: add a user (bcrypt hash) under `users:` in `adguard/conf/AdGuardHome.yaml` with the container stopped, start it, `ssh -L 3000:127.0.0.1:3000 fastpi`; steps in `adguard/docker-compose.yaml` |
| wg-easy | https://wg-easy.holy-grail.ch | native OIDC (custom `email_verified` scope mapping; admin linked by email) | password login disabled (`DISABLE_PASSWORD_AUTH=true`). Shell: set it to `false` in `WireguardVPN/docker-compose.yaml`, `docker compose up -d`, log in at `/login?auto_launch=false`, set it back; lost password: `docker exec -it WireGuard-VPN cli db:admin:reset` |
| Home Assistant | https://ha.holy-grail.ch | `hass-oidc-auth` 1.2.1 (public client) | none over the web: re-add the `homeassistant` auth provider from the shell + restart (see Home-Assistant README) |
| Claude mockups | https://claude-mockups.holy-grail.ch | forward auth (`authentik@file`); the answer-inbox POST is same-origin and rides the session cookie | none over the web (basic auth removed 2026-10-19). Shell: read `Claude-Mockups/www/` and `answers/` directly; steps in `Claude-Mockups/README.md` |
| VPN status (beefy) | https://vpn-status-beefy.holy-grail.ch | forward auth (`authentik@file`), then beefy's wake gate; the page has no login of its own | `ssh -L 8187:127.0.0.1:8087 beefy`, then `http://localhost:8187/` (8087 on beefy's LAN IP is dropped for all but fastpi) |
| VPN status (mouse) | https://vpn-status-mouse.holy-grail.ch | forward auth; Authentik injects port_updater's own HTTP Basic login (middleware `authentik-basic@file`; `homelab-admins` attributes `port_updater_username` / `port_updater_password`) | `ssh -L 8087:127.0.0.1:8087 fastpi`, then `http://localhost:8087/` with the Basic login (`WEB_USER` + `mouse/secrets/port_updater_web_pass`) |

**Dependency-Track (beefy)** is the one admin tool on the internet (Cloudflare tunnel), in its own script `scripts/provision-dt-sso.py`:

| App (slug) | Provider | Group | Notes |
|---|---|---|---|
| Dependency-Track (`dt`) | forward auth `dt-proxy` | `homelab-admins` | https://dt.holy-grail.ch, outer gate (Traefik `dynamic/dt.yml`), then beefy's wake gate |
| Dependency-Track login (`dt-login`, hidden) | OIDC `dt-login`, public (PKCE), scopes openid/email/profile | `homelab-admins` | DT's "Sign in with Holy Grail". Issuer `https://sso.holy-grail.ch/application/o/dt-login/`, redirect `/static/oidc-callback.html`; client id → beefy `Dependency-Track/.env`. Break-glass: DT's local `admin` (only reachable after the forward auth) |

```bash
cd Docker/Authentik && scp -q scripts/apply-sso-env.py beefy:/tmp/ \
  && docker compose exec -T server ak shell < scripts/provision-dt-sso.py 2>/dev/null \
  | ssh beefy python3 /tmp/apply-sso-env.py --base /home/buntu/Projects/Docker
```

**AI chat (ai-server, repo HomeLab-AI-Server)** in `scripts/provision-ai-sso.py`:

| App (slug) | Provider | Groups | Notes |
|---|---|---|---|
| AI chat (`ai`) | forward auth `ai-proxy` | `ai-users`, `ai-admins` | https://ai.holy-grail.ch, Traefik `dynamic/ai.yml` |
| AI chat login (`ai-login`) | OIDC `ai-login`, confidential, scopes openid/email/profile | `ai-users`, `ai-admins` | Open WebUI's login; its role management reads the `groups` claim: `ai-users` -> user, `ai-admins` -> admin |

Members: `-e ADD_USER=<username>` (ai-users), `-e ADD_ADMIN=<username>` (ai-admins, Open WebUI admin); usage in the script header.

### Re-running the provisioning

```bash
cd Docker/Authentik
docker compose exec -T server ak shell < scripts/provision-admin-sso.py | python3 scripts/apply-sso-env.py
```

The script is idempotent. Secrets never touch the terminal or git: the script emits `ENV <dir>/.env KEY=value` lines (client ids) and `FILE <dir>/secrets/<name> <uid>:<gid> <mode> value` lines (client secrets); `apply-sso-env.py` writes them into the gitignored `.env` / secret files, printing names only.

| Line | Written to | How |
|---|---|---|
| `ENV` | `<dir>/.env`, key replaced in place | as the caller, mode kept |
| `FILE` | `<dir>/secrets/<name>`, bare value, no newline | own uid: directly; other owner: `sudo -n install -o -g -m /dev/stdin <dir>/.secret.<random>.tmp` (value on stdin), then `sudo -n mv -f -T` over `<path>`. Refused unless `git check-ignore` says ignored; modes 0400/0440/0600/0640 only |

| Secret | File | Owner, mode |
|---|---|---|
| Grafana | `grafana/secrets/grafana_oauth_client_secret` | 65050:65050 0400 |
| wg-easy | `WireguardVPN/secrets/oidc_client_secret` | 0:0 0400 |
| Floppy (beefy) | `Floppy/secrets/floppy_oidc_providers` (allauth provider JSON with client id + secret) | 65125:65125 0400 |
| Seerr (beefy) | `Seerr/secrets/oidc-client-secret` (no container reads it, only `scripts/configure.sh`) | 1000:1000 0400 |
| Portainer (beefy) | still `.env` (`PORTAINER_OAUTH_CLIENT_SECRET`): no container reads it, only its configure step | |

Restart the app afterwards (it reads the file at start). Preview without writing: `... | python3 scripts/apply-sso-env.py --dry-run` prints `would set` / `would write <path> (<owner> <mode>)`. The AdGuard proxy password is
only set when you pass it in (`docker compose exec -T -e ADGUARD_PROXY_PASSWORD server ak shell ...`),
i.e. when rotating it; otherwise the stored attributes are left untouched. Same for
port_updater's Basic login: `-e PORT_UPDATER_PROXY_USER -e PORT_UPDATER_PROXY_PASSWORD`
(values from `mouse/.env` `WEB_USER` and `mouse/secrets/port_updater_web_pass`), needed again
whenever that password changes.

To add a new app, add a block to `provision-admin-sso.py` using the helpers:

- `oidc(name, redirects, ...)` creates the OIDC provider (client id/secret generated once, kept on rerun)
- `app_for(slug, name, provider, url)` creates the Application and binds it to `homelab-admins`
- `env(path, KEY=value)` hands a non-secret value to `apply-sso-env.py` for the tool's `.env`
- `secret_file(path, "<uid>:<gid>", "0400", value)` hands a secret to it for the tool's secret file
- for forward auth use `proxy(name, host)` instead of `oidc()`

### Admin account (least privilege)

The owner has two accounts: `jane` (everyday) and `jane-admin` (admin rights, email = everyday address as `+admin` plus-address). Config as code: `scripts/provision-admin-account.py` (idempotent, never touches groups; `cat scripts/password_compat.py scripts/provision-admin-account.py | docker compose exec -T server ak shell`). Password + MFA via a one-time link: `docker compose exec -T server ak create_recovery_key 60 jane-admin`. Moving the admin groups over: `docs/admin-split-plan.md`.

### Media groups

Three independent groups (no parent nesting). Owner memberships follow the admin split: `MEMBERS` in `scripts/provision-media-groups.py` (`jane`: streaming-users + streaming-requesters + `homelab-users`; `jane-admin`: all three + `homelab-admins` + `authentik Admins`; `cloud-*` by hand); `REMOVE_EXTRA = False` only adds (phase 2a), `True` also removes unlisted ones (phase 2b). `USER_APPS`: `homelab-users` bound (add-only) to `home-assistant`, `grafana`, `claude-mockups` and `activity` next to `homelab-admins`. Config as code (idempotent; `docker compose exec -T server ak shell < scripts/provision-media-groups.py`; tests `python3 -m unittest discover -s scripts`).

| Group | Apps | Who |
|---|---|---|
| `streaming-users` | Jellyfin (+ wake page), Tracker (+ login) | every invitee, automatic |
| `streaming-requesters` | Requests (+ login), Audiobook requests (+ login) | by hand |
| `streaming-admins` | Radarr, Sonarr, Prowlarr, Bazarr, SABnzbd, qBittorrent (beefy); qBittorrent, SABnzbd, Prowlarr (fastpi audiobooks), ABR admin role; Jellyfin administrator (OIDC plugin `AdministratorGroup`, re-checked at every sign-in) | by hand |

- A requester or admin who should also watch needs `streaming-users` too (groups do not imply each other).
- Cup (image versions of every host) is `homelab-admins`, not a media tool.
- Check who may open what: `ak shell` with `PolicyEngine(app, user)`, `build()`, then `passing` per app (done 2026-10-20 for each group alone: only its own apps pass).

Apps on beefy that are not admin-only live in `scripts/provision-media-sso.py` (same
helpers, but the group is per app); the older arr apps were created by hand (see
`Traefik/docs/2026-10-06-authentik-sso.md`).

| App (slug) | Provider | Group | Notes |
|---|---|---|---|
| Sonarr (`sonarr`) | forward auth `sonarr-proxy` | `streaming-admins` | like Radarr |
| Requests (`requests`) | forward auth `requests-proxy` | `streaming-requesters` | outer gate for Seerr, stays on |
| Requests login (`requests-login`, hidden) | OIDC `requests-login`, confidential, scopes openid/email/profile | `streaming-requesters` | Seerr's "Sign in with Holy Grail" (preview image). Issuer `https://sso.holy-grail.ch/application/o/requests-login/`, redirects `/login` + `/profile/settings/linked-accounts`. Client id goes to beefy `Seerr/.env`, the secret to `Seerr/secrets/oidc-client-secret` |
| My ratings (`tracker`, was "Tracker") | forward auth `tracker-proxy` | `streaming-users` | outer gate for Floppy (beefy), stays on. In `scripts/provision-tracker-sso.py` |
| Tracker login (`tracker-login`, hidden) | OIDC `tracker-login`, confidential, scopes openid/email/profile | `streaming-users` | Floppy's "Sign in with Holy Grail" (allauth, provider id `authentik`). Issuer `https://sso.holy-grail.ch/application/o/tracker-login/`, redirect `/accounts/oidc/authentik/login/callback/`. Client id + secret go to beefy `Floppy/secrets/floppy_oidc_providers` |
| Report a problem (`report`) | forward auth `report-proxy` | `streaming-users`, `streaming-admins` | problem report site https://report.holy-grail.ch (beefy Seerr README "Problem reports"): admins see every report. In `scripts/provision-report-sso.py` (`provision-report-sso.sh`, `--rollback`) |
| qBittorrent (`qbittorrent-audiobooks`) | forward auth `qbittorrent-audiobooks-proxy` | `streaming-admins` | fastpi mouse stack, https://qbittorrent-audiobooks.holy-grail.ch. In `scripts/provision-audiobook-downloads-sso.py` |
| SABnzbd (`sabnzbd-audiobooks`) | forward auth `sabnzbd-audiobooks-proxy` | `streaming-admins` | fastpi mouse stack, https://sabnzbd-audiobooks.holy-grail.ch. Same script |
| Prowlarr (`prowlarr-audiobooks`) | forward auth `prowlarr-audiobooks-proxy` | `streaming-admins` | fastpi mouse stack (MAM indexer), https://prowlarr-audiobooks.holy-grail.ch. Same script |
| Audiobook requests (`books`) | forward auth `books-proxy` | `streaming-requesters` | outer gate for AudioBookRequest (fastpi `Audiobook-Requests`), https://books.holy-grail.ch. In `scripts/provision-books-sso.py` |
| Audiobook requests login (`books-login`, hidden) | OIDC `books-login`, confidential, scopes openid/email/profile + `abr` | `streaming-requesters` | ABR's OIDC login. Redirect `/auth/oidc`. Scope mapping `AudioBookRequest groups` sends `abr_groups`: `admin` for `streaming-admins`, `trusted` (auto-download) for `streaming-requesters`, else `untrusted`. Limit 5 books / 7 days for everyone: `Audiobook-Requests` books-proxy. Client id + secret go to `Audiobook-Requests/secrets/abr_oidc_client.json`, then `Audiobook-Requests/scripts/abr-setup.py` |
| Machines (`server-specs`) | forward auth `server-specs-proxy` | none: every logged-in user | specs.holy-grail.ch (Server-Specs). In `scripts/provision-specs-sso.py` (`REMOVE = True` takes it out again) |
| Due dates (`due-dates`) | forward auth `due-dates-proxy` | user `tomigorn` only (no group) | due-dates.holy-grail.ch (Due-Dates), LAN/VPN; the former MAM points app. In `scripts/provision-due-dates-sso.py` (`REMOVE = True` takes it out again) |

**Wiki public page:** `provision-wiki-sso.py` sets `skip_path_regex` on `wiki-proxy`, so only `/getting-started/` and `/assets/{stylesheets,javascripts,css,images}/…` need no login (anchored regexes, no dot-leading path segments); everything else, `search_index.json` included, stays behind the SSO. Check: `wiki.public-getting-started` and `wiki.private-rest` in `_global/post-update.d/Wiki.sh`.

Run it (the ENV/FILE lines carry the Seerr client id/secret to beefy, names only on screen):

```bash
cd Docker/Authentik && scp -q scripts/apply-sso-env.py beefy:/tmp/ \
  && docker compose exec -T server ak shell < scripts/provision-media-sso.py 2>/dev/null \
  | ssh beefy python3 /tmp/apply-sso-env.py --base /home/buntu/Projects/Docker
```

Then on beefy `~/Projects/Docker/Seerr/scripts/configure.sh` puts them into Seerr.

fastpi audiobook downloaders (no secrets): `docker compose exec -T server ak shell < scripts/provision-audiobook-downloads-sso.py`, then `provision-media-groups.py`.

AudioBookRequest: `docker compose exec -T server ak shell < scripts/provision-books-sso.py 2>/dev/null | python3 scripts/apply-sso-env.py`, then `provision-media-groups.py`.

CVE feeds (forward auth, group homelab-admins; apps `cve` = CVE lookup, `news` = Security news; **removed 2026-12-18, paused**: Miniflux README "Paused"; remove again: `scripts/remove-cve-feeds-sso.py`): `docker compose exec -T server ak shell < scripts/provision-cve-feeds-sso.py`, then `dashboard-look.py` (Homelab tiles).

WG Chores v2 (own OIDC login, group WG; secret to `WG-Chores-v2/secrets/`): `docker compose exec -T -e WG_CHORES_OIDC_FILE=WG-Chores-v2/secrets/oidc_client_secret -e WG_CHORES_MEMBERS="tomigorn <flatmate> ..." server ak shell < scripts/provision-wg-chores-sso.py 2>/dev/null | python3 scripts/apply-sso-env.py`. Adds the users in `WG_CHORES_MEMBERS` to WG when they exist (prints MISSING otherwise; rerun after the signup).

Tracker (Floppy on beefy), written into beefy `Floppy/secrets/`, then on beefy `cd ~/Projects/Docker/Floppy && sudo docker compose up -d --force-recreate floppy`:

```bash
cd Docker/Authentik && scp -q scripts/apply-sso-env.py beefy-direct:/tmp/ \
  && docker compose exec -T server ak shell < scripts/provision-tracker-sso.py 2>/dev/null \
  | ssh beefy-direct python3 /tmp/apply-sso-env.py --base /home/buntu/Projects/Docker
```

### Gotchas

- Do not add `Authorization` to the shared `authentik@file` middleware's
  response headers: Traefik strips headers listed there from requests.
- OIDC redirect URIs are strict, so each tool only works on its one hostname.
- Containers resolve `sso.holy-grail.ch` via `extra_hosts` to `192.168.1.2`.
- New proxy providers need `set_oauth_defaults()` (handled by `proxy()`).
- The embedded outpost takes about 30 s to pick up a new app (404 meanwhile).
- Home Assistant 2026.10 ignores YAML `http:`: proxy trust lives in
  `.storage/http` (`trusted_proxies` `172.24.0.0/16`, as Traefik's IP is unpinned).
- Home Assistant has no password login at all; Holy Grail works only on https://ha.holy-grail.ch (strict redirect URI).
- AdGuard locks out after 5 bad auths for 15 minutes.

### Pending (stage 2)

- [ ] Confirm one SSO login per tool
- [x] wg-easy: set `DISABLE_PASSWORD_AUTH=true` and recreate, remove `WG_EASY_ADMIN_PASSWORD` from `.env` / `.env.example`, verify `/api/auth/password` is rejected (2026-10-19, 403)
- [ ] AdGuard: confirm the UI opens without its own login prompt after SSO
  (2026-10-19: the injected `authentik-proxy` credentials return 200 on `/control/status`;
  the `admin` user is removed)

## Branding

The login page, flow titles, favicon and emails all say **Holy Grail**, not
authentik. Three separate mechanisms, because authentik has no single switch:

**1. Brand object** (System -> Brands, or the ORM). Controls the login page:

| Field | Value |
|---|---|
| `branding_title` | `Holy Grail` |
| `branding_logo` | `holy-grail-logo.png` (the grail icon, 1024px) |
| `branding_favicon` | `holy-grail-icon.svg` (scales crisply in the tab) |
| `footer_links` (on the **Tenant**, not the Brand) | holy-grail.ch, "Help: create your account" (`https://wiki.holy-grail.ch/getting-started/`); authentik adds its own "Powered by authentik" line below (since 2026-12-01 no second credit link). Wrap centred on phones with 48 px tap targets (CSS block "Login/flow footer" in `scripts/dashboard-look.py`). Set by `docker exec -i authentik-server ak shell < scripts/footer-links.py` (blueprints can't reach the Tenant); shows on every flow page |

**2. Flow titles.** The big "Welcome to authentik!" line is the *flow's* `title`,
not a brand setting. Four flows carried it: `default-authentication-flow`,
`default-source-authentication`, `default-source-enrollment` and `initial-setup`.
Since 2026-12-01 (U9): "Sign in" on `default-authentication-flow` and `default-source-authentication` (tab: "Sign in - Holy Grail"), "Pick a username" on `default-source-enrollment`; `initial-setup` unchanged. Set by `docker exec -i authentik-server ak shell < scripts/flow-titles.py`; rollback titles in that script's git history ("Welcome to Holy Grail").

**3. Emails** — see `custom-templates/email/base.html`. `account_confirmation.html` (sign-up verification) is the stock template plus a "Help: create your account" link; diff it against upstream after an upgrade (command in the file).

### Where the logo files live, and why

The icon set lives in **`/home/pi/Projects/HolyGrail-Branding/`**, not in this
project - it is shared with other services and has its own README. Nothing here
holds a copy; `data/media/public/` contains **symlinks** into that store, so
updating the artwork there updates authentik with no copying.

`branding_logo` is **not** a free-form URL. `FileManager.file_url()` passes a value
through untouched only if it starts with `http:`, `https://` or `fa://`; anything
else is resolved as a managed file at `{base_dir}/media/{schema}`, i.e.
`/data/media/public`. A `data:` URI does **not** work - it gets prefixed into
`/files/media/public/data:image/svg+xml;...` and 404s. Files are served over a
**signed** URL (`?token=...`), so fetching `/files/media/public/<name>` without the
token returns 404 - correct, not a fault.

Two mounts in `docker-compose.yaml` make this work, on **both** server and worker:

```yaml
- /home/pi/Projects/HolyGrail-Branding/icons/android-chrome-192x192.png:/web/icons/icon_left_brand.png:ro
- /home/pi/Projects/HolyGrail-Branding/icons:/home/pi/Projects/HolyGrail-Branding/icons:ro
```

The second mounts the store at the **same absolute path** it has on the host. That
is required, not cosmetic: a symlink inside a bind mount resolves in the
*container's* namespace, so a link to `/home/pi/Projects/...` would dangle inside
the container unless that exact path also exists there.

To change the artwork, edit the store and run its deploy script - see
`/home/pi/Projects/HolyGrail-Branding/README.md`. It handles the two things that
are not automatic: Cloudflare caches the logo for four hours (hence md5-prefixed
filenames), and `logo_data()` is `lru_cache`d (hence a restart).

## VPN hint on the app page

From outside, LAN/VPN-only apps stay visible: grey, a line across the tile, the title in grey above the veil (readable in light and dark), a `⚠ VPN` badge (VPN crossed out), not clickable. Tapping one shows "Only works on the VPN or at home" on the tile for 2.5 s; the badge hides meanwhile, so the note never covers it. No banner, all other tiles normal; at home or on the VPN nothing is marked. Login pages are not touched.

| What | Where |
|---|---|
| Script and host list | `custom-templates/holy-grail/vpn-tiles.js` |
| Page override | `custom-templates/if/user.html` |
| Home or outside | HEAD `/if/admin/`: 403 from Traefik = outside, 2xx/3xx = home, anything else changes nothing; every 30 s and on tab focus |

New LAN/VPN-only route: add the host to `LOCAL_ONLY`, then:
```
sudoedit custom-templates/holy-grail/vpn-tiles.js   # root-owned
docker compose restart server   # templates are cached per process; edge stack: ask first
python3 scripts/test_vpn_tiles.py
NODE_PATH=<a node_modules with playwright> bash scripts/vpn-tiles-browser-test.sh
```
Browser test: canary login, page fetched once via the public IP (outside, `--host-resolver-rules`) and once via `192.168.1.2` (home), two fake tiles (Grafana, Jellyfin) added in the browser; it also checks the marked title is on top of the veil and the tap note does not overlap the badge. `--inject` tests a scratch copy before it is live (`VPN_TILES_TEMPLATES=<dir>`); `MOBILE=1`, `SCHEME=light`, `OUT=<dir>` for screenshots.
Undo: `sudo rm custom-templates/if/user.html`, `docker compose restart server`.

## Dashboard look

The user dashboard ("My applications", `/if/user/#/library`) is config as code. It has
sections, self-hosted icons, descriptions, a navy and gold theme, apps opening in a new
tab, and the wake helpers hidden. Re-apply after adding an app or changing the look:

```bash
cd Docker/Authentik
./scripts/fetch-app-icons.sh                                     # icons -> data/media/public/apps/
docker compose exec -T server ak shell < scripts/dashboard-look.py
```

Both scripts are idempotent.

`scripts/restore-report-tile.sh [backup.json]` puts the `report` tile's name, icon, description and section back from a JSON backup (`provision-report-sso.sh --rollback` would delete the whole app).

- **`fetch-app-icons.sh`** downloads SVGs from homarr-labs/dashboard-icons (Apache-2.0)
  at a **pinned commit**. Files are named `apps/<slug>-<md5-8>.svg`; the hash beats
  Cloudflare's 4-hour media cache. The logos are their owners' trademarks and this repo
  is public, so only the script and its icon list are committed. The SVGs live in the
  gitignored `data/`. The script opens the read-only `data/media/public` only to
  create `apps/` once. Our own icons (`icons/<slug>.svg`, Holy Grail style, e.g. the
  avatar picker) are committed and installed by the same script.
- **`dashboard-look.py`** sets only look fields: `group`, `meta_description`,
  `meta_publisher`, `meta_icon`, `open_in_new_tab` and `meta_hide`, plus the brand's
  `branding_custom_css`. Launch URLs, providers, bindings, flows and footer links are
  untouched. It warns about missing slugs and lists apps it doesn't manage. To add an
  app, add a line to `APPS` (and to `ICONS` in the fetch script, or an SVG in `icons/`).
- **Login page scales:** the same CSS shrinks the grail logo and card spacing with the window height (`dvh`), so username, password and button fit without scrolling from 375x667 up; login and recovery flows share the layout.
- **Hidden helpers:** `jellyfin-wake` and `nextcloud-wake` have `meta_hide=True`. That
  only removes the tile; their providers and bindings still work.
- **Sections** sort A to Z in authentik; custom CSS `order` rules make it Media · TV, Media · Audiobooks, Media · Music, Media · General, Downloads · Beefy, Downloads · FastPi, Utilities · Services, Utilities · Documentation, Account, Homelab, Testing in both views (the list container is turned into a flex column for that). Subsections are named `Parent · Child` (no nesting in authentik); the CSS matches the kebab-case id (`Media · TV` = `media-tv`). Spec: `docs/specs/sso-dashboard-subgroups.md`.
- **Descriptions under the tile name** (grid view, >= 768 px): authentik 2026.8 shows
  `meta_description` only in the tile's `⋮` menu (and inline in list view, which is a
  per-browser toggle with no server default). The custom CSS renders that menu's closed
  state in-flow as a caption in the title's font: line 1 the description (a 2-3 word
  noun phrase), line 2 the wake note (`wakes Beefy · ~55 s`, `wakes Tower · ~110 s`),
  dimmer. The note is a `\n` in `meta_description`, shown as a line break with
  `white-space: pre-line` (also in the open menu). The template wraps the text in
  newlines, so pre-line renders a blank first line; the caption hides it with a one-line
  negative margin (`-1lh`, calc fallback) like the list view. That blank line takes
  `::first-line`, so the note is dimmed with a gradient clipped to the text
  (`background-clip: text`) instead, not smaller or italic. The caption area has a fixed
  height with `overflow: hidden` (the popover's UA default is `auto`), so tiles with and
  without a note align and never scroll. So a description with a wake note must be one line (<= 24 characters, tile caption ~158 px wide; enforced by `test_dashboard_look.py`, e.g. "Beta: try before prod"), others <= 30; longer text is cut off at the box bottom. Opening `⋮` still shows the description
  and the admin's "Edit application" link. Verified on an offline copy of the 2026.8.4
  tile DOM (with the template's whitespace text nodes) and stylesheets; check on the
  live page too.
- **List view rows** (phones, < 768 px): authentik renders one string, description `·`
  publisher, so `meta_publisher` is cleared on every app. The CSS keeps the `\n` as a line break (description, then the wake note) and hides the blank first line the template whitespace
  would produce, with a one-line negative margin (`-1lh`, calc fallback). Lines after
  the first can't be styled separately there, so the note is not smaller in list view.
- **Sticky header** (grid and list): the title, view toggle and search stay on top while the list scrolls, below the top bar. Opaque: the navy page gradient (fixed, so it blends in), white in light theme. The header gets fixed heights (76 px one row from 1000 px, 88 px two rows, 83 px under 768 px without the toggle). Under 768 px only the search stays: the title scrolls away (`--hg-head-scroll` 39 px). `.pf-c-page__main` gets `overflow: clip` instead of the stock `hidden`, which would stop sticky.
- **The custom CSS relies on undocumented internal selectors** (`[part=app-list]`,
  `.pf-c-page__header`, `[part=card]`, `[part=card-header-actions-menu]`, `[data-group-id]`,
  `[part=background-wrapper]`, `:host([theme=dark])`), read from the 2026.8.4 source. **Re-check the dashboard after
  every authentik upgrade.** authentik adopts brand CSS into every component, so each
  rule is scoped to dashboard parts. The login and recovery flows were checked
  unchanged, and recovery-link (safe-mode) sessions get no custom CSS at all.
- **Why the navy background is CSS, not `settings.theme.background`:** that attribute
  is an inline style applied in light mode too, where the dark title text would sit on
  navy. The CSS rule is scoped to dark theme; light-mode users keep the stock look plus
  the gold hover ring.
- **Grid or list** is a per-browser toggle (phones always get list view). Admins can't
  set a default. In grid view the description sits behind each tile's ⋮ menu (shown as
  a caption by the CSS); in list view it shows inline.

## Routing

`sso.holy-grail.ch` is routed by Traefik's file provider
(`Docker/Traefik/traefik/dynamic/sso.yml`) to `http://authentik-server:9000`,
on `websecure` with a Cloudflare-resolver TLS certificate.

### Direct login (no Cloudflare, 2026-12-14)

`sso.holy-grail.ch` is DNS only since 2026-12-14: from the internet it reaches Traefik directly (`sso-direct.yml` on `langtool`, AppSec WAF; open worldwide since the evening of 2026-12-14, location changes checked by "Impossible travel" below), from the LAN/VPN through AdGuard as before (`sso.yml`). One login URL for every app, the AI included (forward auth `ai-proxy` on the embedded outpost, Open WebUI OIDC on `sso`). Spec `docs/specs/sso-direct.md`; the earlier AI-only host `auth.holy-grail.ch` with its own outpost is retired (spec `docs/specs/ai-direct-https.md`, git history).

### Client IP (audit log, reputation policy)

Authentik takes the **leftmost** `X-Forwarded-For` entry, and only from a trusted proxy.

| Setting | Value | Why |
|---|---|---|
| `AUTHENTIK_LISTEN__TRUSTED_PROXY_CIDRS` (`.env`) | `127.0.0.0/8,::1/128,10.24.15.3/32` | only Traefik (pinned on `traefik_authentik`) may set forwarded headers; other containers are logged as themselves |
| Traefik `real-ip@file` | XFF = one real client IP | an internet client can no longer prepend a fake IP (before 2026-10-24 it could: fake audit log, dodge or abuse the reputation lockout) |

Details: [Traefik README, Client IPs](../Traefik/README.md#client-ips). If Traefik's IP ever changes, update both, or every login shows Traefik's IP and the reputation policy lumps all users together.

## Test-account workflow

`canary-test` is disabled and groupless by default. To test a logged-in app: `scripts/canary-groups.sh add <group>` (allow-list: `streaming-requesters`, `streaming-users`, `streaming-admins` (only for a test that removes it again, e.g. `Audiobook-Requests/scripts/report-browser-test.sh`), `homelab-users`, `music-users`, `ai-users`; never `ai-admins`), `scripts/canary-enable.sh`, run the test, then `scripts/canary-groups.sh remove <group>`, reset any app-side permission raised for the test (e.g. a Seerr permission bit), `scripts/canary-disable.sh` (also clears all groups), and check with `canary-groups.sh list`. Only the canary, never other users, flows, stages or policies. Tracker, after every Floppy update (beefy awake): `scripts/tracker-browser-test.sh` signs in, adds a film, opens every main page and removes its Floppy account again.

Jellyfin `canary-test` is disabled at rest; a disabled user fails at the OIDC callback. Before a Jellyfin test enable it, at the end disable it: one change at a time, never parallel to a session logout (that crashed Jellyfin once, 2026-10-31).
