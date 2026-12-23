# Bug-hunt: attended applies, per-app networks (S1), lows

Goal: close what the 2026-11-24 audit (FB-xx fastpi, BB-xx beefy, [report](/home/pi/notes/docs/claude/reports/2026-11-24.md)) and the 2026-11-30 night review (S1) left open: the parts that need a restart or recreate, and the lows. Status of every finding checked live 2026-12-23.

Status 2026-12-23: done on fastpi and beefy, nothing pushed. Left: FB-34 (needs a yes); beefy reboot (frees the 512 MB kdump RAM, needs a yes); NetworkManager on beefy kept (renderer switch needs a reboot); weekly release check for rest-server/restic (decided, not built); samba stays `:latest`; delete-early messages stay immediate (decision).

## Done-list: fastpi, no restart

1. ✅ FB-28: every `Docker/*/secrets` folder 700 (or 750 where a container group reads it). Check: `stat -c '%a %n' Docker/*/secrets`, every container that reads a secret still healthy.
2. ✅ FB-29: the 107 root-owned tracked files (HolyGrail-Branding, Authentik custom-templates, HA `auth_oidc`) owned by `pi`, or by the container uid with group `pi` where a container writes them. Check: `find … -user root` empty, `git status` clean of mode changes, Authentik and HA login pages render.
3. ✅ FB-32: avahi-daemon, udisks2, accounts-daemon, nfs-blkmap disabled. Kept: bluetooth + hciuart (Home Assistant's bluetooth integration), wpa_supplicant (Wi-Fi `preconfigured` is the autoconnect fallback), exim4 (rkhunter mails through it). Check: `systemctl is-enabled`, no nfs-blkmap error at the next boot.
4. ✅ FB-33: Cup's API no longer published on `172.24.0.1:8000`; json-exporter reaches it on the Cup network. Check: `ss -tln` has no `:8000` on the gateway, the Cup panel in Grafana still has data.
5. ✅ FB-35: `~/backups/pre-update` keeps 30 days, always the newest folder per project, run by a daily timer. Check: test with a fixture tree first; live: older folders gone, newest per project kept, disk space freed noted.
6. ✅ FB-36/37/38 in `update-project.sh`: a failed plugin test exits 2 and moves the snapshot back; pull mode fails when `docker compose pull` fails (`PIPESTATUS`); the check compares against `compose config --services`, so a new service is checked and a removed one does not trigger a rollback. Check: a failing test per fix in `test_update_project.sh` first, then green.
7. FB-26: moved to the Repo drift item (`docs/working/progress.md` "Repo drift", owner yes 2026-12-23), which covers `10-watchdog.conf`.
8. ✅ FB-31: rest-server upgraded to the current release (official GitHub release binary, checksum), added to an update check; restart outside beefy's backup times. Check: `rest-server --version`, beefy's next backup run succeeds.
9. ✅ FB-20: no `:latest` tag left in fastpi compose files without a reason. Check: `grep -rn ':latest' Docker/*/docker-compose*`.
10. ✅ Restore-test success goes to the digest (`notify.sh digest`). Check: a dry run prints the digest line.

## Done-list: fastpi edge (owner yes 2026-12-23, one at a time, Traefik log + smoke test after each, roll back if broken)

11. ✅ S1: each public app (audiobookshelf, languagetool, backdrop-carousel, avatar-picker, navidrome) on its own `traefik_<app>` network with Traefik, and off `traefik_proxy`. Check: from each public app, `notes`, `wiki`, `tech-radar`, `server-specs` and Traefik `:8080/metrics` no longer resolve or answer; each public app still loads through its route; smoke test green.
12. ✅ FB-19: Traefik and CrowdSec healthchecks (`edge-healthchecks-plan.md`). Check: `docker inspect` health `healthy` for both.
13. ✅ FB-16/17: declared subnet and `ip_range` outside the pins (`network-ipam-plan.md`), one project at a time. Check: `docker network inspect` shows both, every pinned IP unchanged, smoke test green.
14. ✅ FB-08: docker DNS fallback (`Server/10-Docker-Daemon/daemon.json.proposed`), dockerd restart with live-restore. Check: all containers still running after it, a container resolves a name with AdGuard stopped (only if a test without stopping AdGuard exists; else resolver order from `docker exec … cat /etc/resolv.conf`).

## Done-list: beefy

Live check 2026-12-23: BB-11 fixed, BB-15 mostly; the rest below. Repo `HomeLab-BeefyServer` (beefy `~/Projects`), commits on beefy.

15. ✅ BB-14: `update-project.sh` pull mode fails when the pull fails (`PIPESTATUS`), test first (same fix as FB-37).
16. ✅ BB-12: bind-path backups in `update-project.sh` go through the helper container like `vol:` (no `sudo` under `NoNewPrivileges`), test first.
17. ✅ BB-22 … BB-26 own code: `band_render.py` writes `state.json` atomically per image; `sent.jsonl` keeps 14 days; `abs-key-rotate.py` deletes the new key on any `OSError`; `clamav-hook.py` rotates under the flock; Seerr tests use unique module names and the live LibreTranslate test needs an env flag. Each with a failing test first; check: the repo suite (`unittest discover` on Seerr passes as a whole).
18. ✅ BB-16/17/18: maintenance window knows every night unit incl. buntu's user units; `jellyfin-beta-rows` in a free 04:4x slot, `Persistent=false`; night-schedule doc regenerated from `systemctl list-timers`, `rebuild-local.timer` description fixed. Check: `systemctl list-timers`, window script dry run.
19. BB-19: moved to the Repo drift item (covers `10-require-srv-video.conf`, ryot-db-backup, jf-intro-hold-once; the drift check exists: `repo_drift.py`). Only the `wgc-build` network and `wgc-gradle-cache` volume stay here (BB-21 cleanup).
20. ✅ BB-27 + BB-15 rest: Portainer-Agent and DT `.env.example` fixed, DT v4 IPs pinned with "down v5 first", `SEERR_OIDC_CLIENT_SECRET` as a secret file, `floppy.redis-pin` digest consistent. Check: Seerr recreated healthy, OIDC login works (canary), post-update checks green.
21. ✅ BB-13 + BB-21: backup EXCLUDES has `*.failed-update-*` plus a prune; `~/backups` 30 days, newest per kind kept, repo-tree `Movie-Downloads/backups/` moved to `~/backups`; the two `jellyfin-pre-*.tgz` deleted. Check: fixture test, then live sizes (disk space).
22. ✅ BB-10: `clamav-queue` runs as `65133:1100` (plan in `container-hardening.md`). Check: healthy, a queued scan still passes.
23. ✅ BB-09: `ip_range` per `network-ip-range.md`, network recreated with its members down. Check: pinned IPs unchanged, downloads stack healthy.
24. ✅ BB-20: desktop packages, snaps and unused daemons purged (owner yes 2026-12-23; ~4 GB of SSD disk space, 512 MB RAM after the next reboot when kdump goes). Backup first: `dpkg --get-selections`, `snap list`. Check: Jellyfin, downloads and SSH still work, `systemctl --failed` empty. The reboot itself waits for a yes.
25. ✅ Digest: beefy's backup, restore-test and delete-early success notices collected into one nightly message; `oob-alert.sh` synced with fastpi's (host file corrected: beefy has its own copy). Check: a dry run prints the digest.

## Not in this item, needs its own yes

- FB-34: a firewall and SSH change, yes-first; details in the private notes (report 2026-11-24).

## Untouched

Home Assistant config and Zigbee (owner works on them in another session), Authentik flows and policies, Cloudflare.

## Decisions

- 2026-12-23 owner: edge restarts approved for today, one at a time with checks; S1 by per-app networks (H-2); beefy woken for BB items incl. the desktop purge; backups older than 30 days deleted, newest per project kept, with a timer.
- 2026-12-23 owner: claude-config commit 776fd06 stays (owner pushes); beefy retention deletions (80 Jellyfin pre-change backups, `rules.v6.pre-ryot`) accepted; delete-early messages stay immediate (own replies); build a weekly GitHub-release check for hand-installed binaries (rest-server, restic) that writes a digest line; audiobookshelf pinned to 2.39.0, samba stays `:latest` (build matches no tag).
