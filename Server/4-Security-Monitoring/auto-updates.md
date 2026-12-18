# Auto-updates and fast CVE detection

**Verdict:** auto-update yes, but by tier, not "everything". Stateless stacks: auto, with a cool-down, a functional check and automatic rollback. Stateful / DB-migrating stacks and the edge: detect within the hour, notify with the exact command, a human applies. Reason: a rollback can only undo an image, not a one-way data migration, and the edge is what every other check (and your access) runs through.

## What runs

| Piece | When | What | State |
|---|---|---|---|
| `security-code-scan.timer` → `security_scan.py code` | daily 03:40 | every image the two repos refer to (compose `image:` with `${VAR}` from `.env`/`.env.example`, Dockerfile `FROM`; local builds left out, their bases scanned) → cached CycloneDX SBOM per image → `trivy sbom` against the current DB | **enabled** |
| `security-image-scan.timer` → `images` | 04:10 | running digests on fastpi, beefy, tower (registry copy, no pull on tower) | existed; now also diffs findings |
| `NewFixableImageVulnerability` | on a new finding | no message of its own (`notify: digest`): the 19:00 daily digest lists fixable CRITICAL/HIGH findings first seen in 24 h, grouped per CVE | **enabled** |
| `auto-update.timer` → `Docker/_global/scripts/auto_update.py` | 03:10 | tiers in `Docker/_global/auto-update.conf`; an apply pulls and recreates only the services whose ref is due (and backs up only their data); a timeout or error in one row = result `error`, the run goes on, `state.json` and the `.prom` files are always written; suggested commands carry the row's `CHECK=` | **enabled** (auto tier) |
| `rebuild-local.timer` → `Docker/_global/scripts/rebuild_local.py` | 23:23, each image on its weekday | local builds in `Docker/_global/rebuild-local.conf`, see "Local builds" | **enabled** |
| beefy: same script, own `auto-update.conf` | 04:12 | see [beefy](#beefy) | **enabled** (auto tier) |
| `AutoUpdateNightly` | hour after the run | no message of its own (`notify: digest`): the 19:00 daily digest lists per host what was updated / rolled back / held / waiting; failures and rollbacks keep their own alerts | **enabled** |
| drift (every row, before its update check) | during the run | a container whose image ref (or, for a digest pin, image id) differs from what the compose file declares (`docker compose config`, with `.env`): result `drift` (🔁 recreate needed, with the `SERVICES=… update-project.sh <dir> recreate` command), never `available`/`updated`; no registry check for it. `auto`/`edge-auto` rows recreate it through `update-project.sh` (checks, rollback; result `recreated` ♻️, same deadline, `MAX_APPLY`, resource floor); a rolled-back drift recreate is not retried (state `drift_bad`); `notify`/`edge` rows only report | **enabled** |
| shared tags (end of every run) | after the updates | containers left on the old image of a tag another project pulled: recreated via `update-project.sh <dir> recreate` for `auto`/`edge-auto` rows (same deadline, `MAX_APPLY`, resource floor, major-jump hold), else logged; `container_image_stale.prom` → `ContainerImageStale` (`grafana/prometheus/rules/image-drift.yml`); details `Docker/_global/scripts/README.md` "Shared tags" | **enabled** |
| `AutoUpdateRollbackFailed` | at once | email + Telegram; the script also pages via `oob-alert.sh` (bypasses the edge) | **enabled** |
| unattended-upgrades + `os-update-report.sh` | fastpi 05:15, beefy 04:34 | all origins except the Docker engine, majors pinned, needrestart for an allowlist, report → digest; see [OS packages](#os-packages) | **enabled** |
| tower: `tower-update.timer` (fastpi user timer, repo HomeLab-Unraid-Tower `bin/tower-update.sh`) | hourly 22:41–05:41, once a day while tower is awake | plugins + Cup agent images (24 h cool-down, check, rollback), Nextcloud and Unraid OS reported; results `auto_update_result{host="tower"}` → same digest section; tower is left out of `AutoUpdateNotRunning` (it sleeps for days) | **enabled** |
| `crowdsec-autoupdate.timer` | 05:07 | CrowdSec engine patch/minor + hub, own verify/rollback | existed |

## Tiers (`Docker/_global/auto-update.conf`)

| Tier | Projects | Behaviour |
|---|---|---|
| `auto` | Claude-Mockups, Wiki, Server-Specs, Notes (static caddy), M4b-Merge-Dashboard, DDNS, sbb-easyride-taxreport, Cup (owner 2026-11-11, check: `/api/v3/json` lists images), grafana exporters node-exporter, blackbox-exporter(-wan), json-exporter (owner 2026-11-11, check: `grafana/scripts/exporters-scraped.sh` = each scraped up by Prometheus since its restart) | new digest of the tag in the repo → wait `COOLDOWN_HOURS` (24) → pull → refuse a major jump (OCI version label) → `update-project.sh recreate` (container verify + `CHECK` command) → rollback on failure; a rolled-back digest is held until the tag moves again |
| `notify` | audiobookshelf, Home-Assistant, grafana core (Prometheus, Alertmanager, Grafana, InfluxDB, telegraf; backs up the Grafana + InfluxDB volumes), mouse (backs up qBit + SAB config, `mouse_mousehole`, `mouse_gluetun-data`), antivirus autoheal, Docker-Socket-Proxy, Portainer (backs up `docker_portainer_data`), Audiobook-Requests (digest-pinned) | Telegram with the exact `update-project.sh … pull <backups>` command; nothing pulled |
| `notify`, custom builds | Avatar-Picker, M4b-Auto-Merge, BackdropCarousel, Stonks, LanguageTool/Raspi | never pulled (`build:` or a local tag): reported as `local_build` (quiet); rebuilt weekly by `rebuild-local`, see "Local builds" |
| `edge` | Authentik (backs up `authentik_database-pg18`), Traefik, WireguardVPN (backs up `./wg-easy-v15`), CrowdSec (backs up both volumes; engine/hub also by `crowdsec-autoupdate`), Beefy-Waker, Tower-Waker | like notify (machine.md: owner's yes) |
| `edge-auto` | cloudflared, adguard (owner 2026-10-25) | like auto, check = canary / DNS / public route; failed rollback → OOB page |
| not listed | LoyaltyCards, LoyaltyCards-Sync; tower has its own updater (HomeLab-Unraid-Tower `docs/updates.md`) | untouched; `test_auto_update.py` fails when a compose project is neither in the conf nor in its `UNMANAGED` list |

Only the digest behind the tag written in the repo moves, so the repo stays the truth: the ref checked is the one compose declares, not the container's own (a container left on `:latest` while compose pins a digest is `drift`, not an update). Version bumps of pinned tags (`v3.15.1` → `v3.16.0`) need a repo edit: the weekly version bump (below) does them.

## Local builds (rebuild-local)

| | |
|---|---|
| What | `rebuild_local.py`, list `Docker/_global/rebuild-local.conf` (keys documented there). One entry per night or two, serialized (lock), RAM floor 1.2 GB available + 15 GB disk before the build and before the recreate |
| Images | Mon tower-waker, beefy-waker, audiobook-importer · Tue avatar-picker · Wed m4b-auto-merge, mouse-port-updater · Tue ai-server-waker · Thu clamav-local, virustotal-local · Fri languagetool-local · Sun tang · Sat backdrop-carousel, stonks, activity, tech-radar · Sun claude-mockups-answer-inbox · `test_every_local_build_is_rebuilt_weekly` fails for a compose `build:` missing from the list · (wg-chores v1 frozen since 2026-11-14, replaced by v2) |
| Steps | digest-pinned `FROM` → pin set to the tag's current digest · running image tagged `rollback.invalid/<repo>:<date>-<project>` (else the containerd image store drops it once the build moves the tag; a running image already gone = `error`, no build) · `build --pull --no-cache` (one retry after 60 s) · fingerprint (image Env, apk/dpkg/Python packages, build context; the running image's fingerprint is remembered, so a context-only change such as a script edit counts; without one, an image older than its context's last commit counts as changed): unchanged → old image kept, nothing restarts · tests in the new image (`unittest`, `test`) · `update-project.sh recreate` (container checks, `check`, post-update check, rollback to the previous image) · moved pin committed (that file only, never pushed) |
| OS fixes | a base image lags the distro repos by days (alpine/debian/ubuntu images still ship the busybox, sqlite, openssl, login fixes the repos already have), so `--pull` alone leaves them. Every Dockerfile in this list whose last stage is not `scratch` runs `apk upgrade --no-cache` / `apt-get -y upgrade` (Jellyfin: its own packages held); `test_rebuilt_images_with_an_os_in_the_last_stage_upgrade_its_packages` fails without it. Third-party images cannot be fixed this way: they wait for the vendor's rebuild (digest/tag bump), Go-binary CVEs (`stdlib`) need a new release |
| Guard | optional `guard` (shell) before the build and before the recreate; non-zero = `deferred` (no alert, next week), e.g. beefy's Jellyfin while someone plays |
| Failure | old image back on its tag, pin reverted, Telegram (oob-alert.sh); the Monday digest lists failed ones or none successful in 15 days |
| Metrics | `rebuild_local_result{project,result,reason}`, `rebuild_local_last_ok_timestamp_seconds`, `rebuild_local_last_run_timestamp_seconds` in `rebuild_local.prom` |
| By hand | `python3 Docker/_global/scripts/rebuild_local.py [--dry-run] <project>` (named = any weekday; `REBUILD_FORCE=1` recreates an unchanged image, `TEST_FORCE_FAIL=1` = rollback drill; as pi set `REBUILD_STATE`/`REBUILD_TEXTFILE` to a scratch dir or run `sudo systemctl start rebuild-local`) |
| Install | `sudo install -m 0644 Docker/_global/systemd/rebuild-local.{service,timer} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now rebuild-local.timer` |
| Test | `python3 Docker/_global/scripts/test_rebuild_local.py` |
| beefy | same script, own list `Docker/_global/rebuild-local.conf` in the beefy repo, timer 04:27 in the maintenance window (Mon Antivirus, Fri Subtitle-Translate = libretranslate-local, Sat Jellyfin); Seerr and FlareSolverr keep their own rebuild timers; results come to fastpi as `rebuild_local_beefy.prom` (security-av pull 04:20, so the next morning) |
| Updates shown | Cup cannot check a local image: `security_scan.py cup` (subject `localbase-<host>`, fastpi + beefy) checks each local build's Dockerfile bases against their registry: `base` = a pinned base tag points to a new digest (the next weekly rebuild moves it), `upstream` = a newer `X.Y.Z` release of a versioned base (e.g. `libretranslate/libretranslate:v1.9.6` → v1.9.7). Dashboard Updates: 'Images to update', columns base / upstream, rows 'base image update' / 'upstream release'; Monday digest lists them |
| Not covered | LoyaltyCards-Sync (parked). Newer base tags (`rust:1.91-alpine` → 1.92) and lockfiles: the weekly version bump (below) |

## Version bumps (weekly)

| | |
|---|---|
| What | `auto_update.py --bump` (code in `scripts/version_bump.py`): newer version tags in `Docker/*/docker-compose.yaml` (literal, `${VAR:-default}`, or `.env` + `.env.example`), moved digest pins (`tag@sha256:…`), newer base tags in the Dockerfiles of `rebuild-local.conf`, lockfiles (`Cargo.lock`, `package-lock.json`, `uv.lock`) in those build contexts |
| Newer | same tag shape (digits replaced: `vN.N.N`, `N.N-alpine`, `N.N.N.N-lsN`), no pre-releases |
| Release age | images `BUMP_MIN_AGE_DAYS` (3): image created date (newest tag first, at most 3 probed); a moved digest pin counts from when the tool first saw it. Lockfiles `BUMP_LOCK_MIN_AGE_DAYS` (7), by the tools' own gates: cargo `CARGO_REGISTRY_GLOBAL_MIN_PUBLISH_AGE` (cargo 1.100+), npm `--min-release-age` (npm 11.10+), uv `--exclude-newer "7 days"` (uv 0.9.17+); an older tool fails that lockfile, nothing changes. No downgrades: cargo's gate re-resolves "as of 7 days ago" and would downgrade newer locked crates, so only its upgrades are applied (`cargo update -p name@old --precise new`, gate on); any lockfile result that still lowers a package is refused (`error`, "would downgrade …") |
| Applied | compose bump of an `auto` row, same major: snapshot, edit, `update-project.sh pull` (backups, checks, post-update check, rollback) → commit (compose file or `.env.example`, never pushed). Own build (base tag, lockfile), same major, this repo: edit, `rebuild_local.py <project>` (build, tests, recreate, checks, rollback) → commit |
| Prepared only | edge (Traefik, Authentik, CrowdSec, AdGuard, cloudflared, WireGuard; tiers `edge`, `edge-auto`), `notify` rows, projects not in `auto-update.conf`, other repos (Stonks): digest line with the file and line to edit (`where` label) |
| Reported only | a major version (`result="major"`): digest line with the proposed tag and the edit |
| Failure | files back, the bump held back until a newer version appears (`/var/lib/version-bump/state.json`), Telegram (`oob-alert.sh`); a file with uncommitted changes is left alone (`dirty`) |
| When | fastpi Sun 00:47 (`version-bump.timer`; waits up to 1 h for a running rebuild-local; no apply starts after `BUMP_DEADLINE` 02:30); beefy Sun 04:27 in the maintenance window |
| Metric | `version_bump_result{project,kind,name,from,to,age_days,result,where}`, `version_bump_registry_auth{mode}` in `version_bump.prom` (no HELP/TYPE); beefy's copied by `beefy-idle-pull` as `version_bump_beefy.prom` |
| Digest | 19:00 section "⬆️ Version bumps and Docker engine": runs of the last 30 h, one line per bump (waiting left out), beefy's engine result, a 🔑 line when a run was anonymous; `VersionBumpNotRunning` (9 days, digest) |
| Docker Hub login | `Docker/_global/secrets/dockerhub.env` (`DOCKERHUB_USER=`, `DOCKERHUB_TOKEN=` a read-only personal access token, mode 600): each bump and nightly auto-update run does `skopeo login` (`~/.config/containers/auth.json`) + `docker login`. Without it: a stored `docker login` (`stored`; skopeo reads `~/.docker/config.json` too), else anonymous |
| Registries | tag lists with `skopeo list-tags` (`--no-creds` fallback when a login is refused), age and digest with `docker buildx imagetools inspect`; Docker Hub's anonymous pull limit (100/h) is shared by fastpi and beefy (one IP), a login has its own (200/h): one weekly run per host is far below it, repeated dry runs are not. A registry that does not answer = `error`, nothing changes. beefy builds the lockfiles with `BUMP_BUILD_NETWORK=host` (bridge builds have no DNS there) |
| Dry run | `python3 Docker/_global/scripts/auto_update.py --bump --dry-run [project]`: lists every bump with its age and what would happen; lockfile updates run in a throwaway build, the repo is not touched |
| Install | `sudo install -m 0644 Docker/_global/systemd/version-bump.{service,timer} /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now version-bump.timer` (needs `skopeo`) |
| Pause | `sudo systemctl disable --now version-bump.timer` |
| Test | `python3 Docker/_global/scripts/test_version_bump.py` |

## Switches

| Action | Command |
|---|---|
| Enable the edge for one stack (not Authentik: it migrates its DB) | in `auto-update.conf` change `edge` to `edge-auto` on its line |
| Move a stack between tiers | edit its line (`auto` / `notify`) |
| Cool-down | `Environment=COOLDOWN_HOURS=24` in `Docker/_global/systemd/auto-update.service`, then `sudo install -m644 … /etc/systemd/system/ && sudo systemctl daemon-reload` |
| Pause | `sudo systemctl disable --now auto-update.timer` |
| Dry run | `python3 Docker/_global/scripts/auto_update.py --dry-run [project]` (drift: logged with `would recreate`, nothing recreated; `--help` or an unknown option/project prints usage and does nothing, exit 0/2; needs write access to `/var/lib/auto-update`: run as the service, or set `AUTO_UPDATE_STATE`/`AUTO_UPDATE_TEXTFILE` to a scratch dir) |
| Rollback drill | `TEST_FORCE_FAIL=1 CHECK='…' Docker/_global/scripts/update-project.sh <dir> recreate` → `ROLLED BACK`, exit 1 |
| Log | `journalctl -u auto-update` ; backups in `~/backups/pre-update/<date>/<project>/` |

## Risks and mitigations

| Risk | Mitigation here | Left open |
|---|---|---|
| Breaking change in a new image | stateless stacks only; functional check; automatic rollback; never across a major (OCI version label) | an image without a version label can still jump a major under `:latest` |
| One-way DB migration | stateful stacks are `notify`; the command backs up first | the human still has to read the release notes |
| Compromised tag / registry account (supply chain) | 24 h cool-down (a hijacked tag is often noticed and replaced within hours to days); digest recorded per night (old → new in the summary); hourly CVE scan of the new digest | no signature/provenance check (cosign) yet; the cool-down is a delay, not a proof |
| Tooling itself (Trivy) | pinned by tag + multi-arch digest in `TRIVY_IMAGE` (`security_scan.py`); runs without socket access in the remote mode; the hourly code scan SBOM-scans the pinned image itself, so a fixable CVE in it raises `NewFixableImageVulnerability` | newer releases are not announced (Cup only sees running containers): bump by hand, steps in the Security README |
| Edge break locks you out | edge stays notify; `edge-auto` pages over `oob-alert.sh` (direct Telegram, DoH) | the owner decides per stack |
| Exploit faster than the cool-down | `notify` + hourly detection tell you within an hour of the DB update; apply by hand | `COOLDOWN_HOURS` is a trade-off you set |

## Costs (measured 2026-10-24 on fastpi)

| Item | Cost |
|---|---|
| Hourly code scan, steady state | ~30 s, ~1 s CPU; no registry traffic except up to 4 Docker Hub + 12 other SBOM rebuilds/h (each SBOM refreshed daily) |
| First SBOM fill (≈70 refs) | ~1.5 min per 16 images; complete within ~a day at the hourly budget |
| Trivy DB | 130 MB download, only when stale (published about daily, ~21:15 local): new CVEs show within an hour of that instead of at 04:10 next day |
| Nightly auto-update | ~2 min for ≈40 refs (3 s pacing) + ~1 min per applied update |
| Docker Hub | 100 manifest requests/h per account (header `ratelimit-limit: 100;w=3600`) and 429 on bursts — hit at 02:39 tonight by repeated test runs; the pacing + SBOM budget keep a normal night far below |
| RAM / disk floor | nothing pulls or builds SBOMs below 1200 MB available or 20 GB free |

## Can a scanner see components from the code?

| Source | Recognised | Note |
|---|---|---|
| compose `image:` | yes (here: own parser) | Trivy has no compose support; `${VAR}` needs `.env` (fastpi) or `.env.example` (beefy mirror) |
| Dockerfile `FROM` | yes | the base, not what `RUN apk add` installs: local builds are only as good as their base scan |
| lockfiles (`package-lock.json`, `requirements.txt`, `go.sum`) | yes, `trivy fs` | none of the stacks here ship app code with a lockfile worth it; not wired |
| misconfig (`trivy config`) | Dockerfile yes, compose no | noisy (USER, HEALTHCHECK); skipped |
| secrets | yes | gitleaks over the published history already does this daily |

A tag in the code is not a version: `:latest` / `:stable` resolve to whatever the registry has today, so the code scan answers "what would I get", the nightly scan "what runs".

## OS packages

| | fastpi (Debian 13) | beefy (Ubuntu 26.04) |
|---|---|---|
| Origins | Debian, -security, -updates, Raspberry Pi archive (kernel, firmware), Docker, HashiCorp, OpenTofu, CISOfy | Ubuntu, -security, -updates, ESM, Docker, CISOfy |
| Never unattended | Docker engine (`docker-ce`, `docker-ce-rootless-extras`, `containerd.io`, blacklisted): its upgrade restarts the daemon, on fastpi with it the edge | same (restarts every container) |
| Majors | `homelab-hold-majors.pref` pins Docker, compose, buildx, containerd, tofu, Lynis to their major (u-u respects the pin, tested 2026-11-30); a newer one is reported | same file |
| Services | `needrestart` restarts only an allowlist of stateless host daemons (ssh, cron, exim4, journald, udevd, …); Docker, containerd, network, own units and running jobs are reported | same |
| Kernel | installs, never reboots: reported (`OsRebootPending`), reboot attended | nightly power-off activates it; `kernel-reboot.timer` 04:40 reboots when the flag is older than 12 h (beefy did not power off since), nobody streams (Jellyfin sessions), no keep-awake hold and no window job runs; else deferred to the next night |
| After each run | `os-update-report.sh` (ExecStopPost of `apt-daily-upgrade.service`, also on failure): `dpkg --audit`, Docker client check (`docker`, `compose`, `buildx`) → on failure downgrade to the old version + `apt-mark hold`; writes `os_updates.prom` | same script (`/usr/local/sbin/os-update-report`), file `/var/lib/os-updates/os_updates.prom`, copied by `beefy-idle-pull` |
| Release upgrade (trixie → forky, 26.04 → 28.04) | attended | attended |

Alerts (`Docker/grafana/prometheus/rules/os-updates.yml`):

| Alert | Route |
|---|---|
| `OsUpdateFailed` (run failed, dpkg half-configured, Docker client rolled back) | Telegram (warning, once, muted at night) |
| `OsUpdatesInstalled`, `OsUpdateWaiting` (engine / major / other), `OsRebootPending`, `OsServicesRestartPending`, `OsUpdateReportStale` | 19:00 digest only |

| Action | Command |
|---|---|
| Install / update (fastpi) | `Server/4-Security-Monitoring/apt/install.sh` (backs up the replaced files to `/var/backups/os-updates/<date>/`) |
| Dry run | `apt/install.sh --check` (= `sudo unattended-upgrade --dry-run --debug`) |
| Test | `bash apt/test_os_update_report.sh` |
| Docker engine by hand | `sudo apt-get install docker-ce docker-ce-rootless-extras containerd.io`; fastpi afterwards: restart the containers that mount docker.sock (Security README) |
| New major | upgrade by hand, then raise its pattern in `apt/homelab-hold-majors.pref` and re-run install (beefy repo copy too) |
| Rollback | restore `/var/backups/os-updates/<date>/etc/…`, `sudo rm /etc/apt/preferences.d/homelab-hold-majors.pref /etc/needrestart/conf.d/50-homelab.conf /etc/systemd/system/apt-daily-upgrade.service.d/os-update-report.conf && sudo systemctl daemon-reload` |
| beefy | its repo `Server/11-OS-Updates.md`; `os-update-report.sh` and its test are verbatim copies of `apt/` here (change here, test, copy) |

## beefy

Same `auto_update.py`, `test_auto_update.py`, `update-project.sh`, `test_update_project.sh`, `image-cleanup.sh` (+ tests): verbatim copies in beefy's `Docker/_global/scripts/` (change them here, run the tests, copy). Host differences come from the unit's environment and the script's location. beefy repo README "Image auto-update".

| Item | beefy |
|---|---|
| When | 04:12 (inside the 03:55–04:45 window, after the 04:05 scan); `AUTO_UPDATE_APPLY_BY=04:16`: nothing starts later, the rest is `deferred` to the next night; `AUTO_UPDATE_MAX_APPLY=2` projects a night; `TimeoutStartSec=600` hard stop. No wake of its own |
| auto | Movie-Downloads flaresolverr, recyclarr, vpn-status; Cup-Agent cup-agent, socket-proxy-unix; Seerr seerr-proxy, download-now (owner 2026-11-11); Jellyfin popular (owner 2026-11-11, check: `/hss-popular/health` local and through the public route) (pinned tags except socat) |
| notify | socket proxies (digest-pinned since 2026-11-11, A-30) + autoheal (docker.sock), gluetun + *arr + qBit + SAB (state; gluetun carries the VPN namespace), Floppy (pinned by digest), Dependency-Track, Jellyfin jellyfin, Antivirus, Portainer-Agent; Jellyfin, clamav are local builds (`local_build`, detected from compose `build:`) |
| Keep-awake | the unit holds `beefy-keep-awake` while it runs and releases only its own hold |
| Docker | the unit has the `docker` group; by hand (`buntu`) both scripts fall back to `sudo -n docker` |
| Result | `/var/lib/auto-update/textfile/auto_update.prom` → `security_scan.py updates` (security-av, 04:20) → `auto_update_beefy.prom` here (only `host="beefy"` samples) → `AutoUpdateNightly{host="beefy"}` |
| Out-of-band page | none on beefy (no Telegram secret there): `AutoUpdateRollbackFailed` is the page, after the 04:20 pull |
| Docker Hub | beefy and fastpi share one public IP, so one anonymous 100 requests/h budget: the runs are an hour apart. A token in beefy's `Docker/_global/secrets/dockerhub.env` gives beefy its own (Version bumps above) |

## Not covered yet

- Auto rows without a customization check yet (`post-update.d`): M4b-Merge-Dashboard, DDNS, sbb-easyride-taxreport (`NO_CHECK_YET` in the test); they roll back on the `CHECK` command only.
