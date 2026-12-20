# Decommission home.holy-grail.ch

## Goal
Retire the old landing page: the `holy-grail.ch` apex redirects to the SSO login, and every check that used `home` moves to a path that will still exist afterwards. The `home.yml` route, the `homelab-dashboard` container and the `~/landingpage` repo are retired. Cloudflare is changed only by the owner.

## Status
2026-12-20: done. Items 1–10 verified (verifier, all pass); 11: owner deleted the Cloudflare record, `dig +short @1.1.1.1 home.holy-grail.ch` empty, smoke-test 211/0; 12 committed.

## Done-list
Test first: every new check is written and passes before anything about `home` is removed.

| # | Item | Verified by |
|---|---|---|
| 1 | The checks that exercise Traefik and CrowdSec use `https://sso.holy-grail.ch/if/flow/default-authentication-flow/` (200) instead of `home`: smoke-test "public site", "community IPs blocked", "clean IP passes"; `post-update.d/Traefik.sh` `traefik.crowdsec-bouncer`; `CrowdSec/scripts/crowdsec-autoupdate.sh` `TRAEFIK_HOST` (plus the path); the `Traefik` line in `auto-update.conf` | smoke-test green; `post-update-check.sh Traefik` green; the probe function in `crowdsec-autoupdate.sh` in `DRY_RUN=1` mode |
| 2 | The tunnel checks use `wiki.holy-grail.ch` through Cloudflare and expect `302` to `https://sso.holy-grail.ch/application/o/authorize/`: `post-update.d/cloudflared.sh` `cf.public-path`, the `cloudflared` line in `auto-update.conf` | `post-update-check.sh cloudflared` green; the `auto-update.conf` command run by hand, exit 0 |
| 3 | `fastpi-boot-check.sh` `public` checks two paths: the tunnel (`wiki` 302 to `sso…/authorize`, via DoH) and the direct `sso` login page (200) | boot-check test with `BC_CHECK` unset, `public` kind run by hand; existing tests green |
| 4 | A broken path makes each check red: the tunnel checks fail against a wrong host or code, and the `sso` checks fail on a non-200 | each changed check run once against a deliberately wrong expectation, seen red |
| 5 | `apex.yml`: `holy-grail.ch` → temporary redirect (Traefik sends 307; it already did for `home`) to `https://sso.holy-grail.ch/`; HSTS header `max-age=31536000; includeSubDomains; preload` unchanged; middleware renamed `apex-to-sso` | `curl -sI --resolve holy-grail.ch:443:192.168.1.2 https://holy-grail.ch/` shows 307 + `location: https://sso.holy-grail.ch/` + the HSTS header; `docker logs traefik --since 2m` has no error |
| 6 | `home.yml` removed; `homelab-dashboard` stopped and removed (`docker compose down` in `~/landingpage`), no volumes (only read-only bind mounts) | `docker ps -a` has no `homelab-dashboard`; `https://home.holy-grail.ch/` from the LAN gives 404; Traefik log clean; smoke-test green |
| 7 | `homelab-dashboard` removed from the smoke-test `running` list | smoke-test green |
| 8 | Docs: Traefik README (apex row, compress row), `pi-hardening-runbook.md`, `container-hardening.md` (UID 65034 row: retired), CrowdSec / cloudflared / Auto-Reboot READMEs wherever they name `home`; `landingpage` row removed from `Docker/_global/checklist.md` | `grep -rn "home\.holy-grail\|homelab-dashboard"` in `~/Projects` hits only this spec, the roadmap and archived specs |
| 9 | `~/landingpage/README.md` starts with a "Retired 2026-12-20" note (what replaced it, the container is gone) | read the file |
| 10 | Open list `~/notes/docs/claude/open-2026-12-19.md`: items 10 and 16 dropped, item 25 done | read the file |
| 11 | ✋ The owner deletes the Cloudflare DNS record `home`; afterwards `dig +short @1.1.1.1 home.holy-grail.ch` is empty and the smoke-test is still green | real `dig` + smoke-test after the owner says it's done |
| 12 | Commits: one in `~/Projects` (`Traefik, Global, CrowdSec, Auto-Reboot: …` split into chunks that belong together), one in `~/landingpage`; no push | `git log` in both repos, signed |

## Untouched
- Cloudflare (DNS, tunnel, public hostnames): owner only.
- No edge restart: Traefik hot-reloads route files.
- `~/landingpage` stays on disk: claude-here allowlist and its test, the backup list, and the Notes roadmap source keep it.
- Other `sso` routes, Authentik flows, CrowdSec config.

## Decisions
- 2026-12-20: Decided in item 25 (all ⭐): apex temporary redirect → sso (307); public-path checks → sso; route, container and repo retired; items 10 and 16 dropped; the owner deletes the Cloudflare `home` record.
- 2026-12-20: The tunnel checks use `wiki` (302 to `sso…/authorize`) because `sso` is DNS-only and does not go through the tunnel. The boot check covers both the tunnel and the direct `sso` path.
- 2026-12-20: The `landingpage` row is removed from `checklist.md`.
