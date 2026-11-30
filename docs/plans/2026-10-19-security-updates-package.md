# Security + updates package (fastpi / beefy / tower)

User decisions (2026-10-19, all = my recommendations): nightly new-files ClamAV scan on all three with quarantine; instant scan on SABnzbd + qBittorrent completion on beefy; retire fastpi's inotify watcher; rkhunter + chkrootkit + Lynis weekly on fastpi/beefy (Telegram-only alerts); Cup agent on tower, tower OS/plugin update exporter, Cup per-server metrics, Grafana "Updates" dashboard, weekly digest; Unraid Telegram notifier by hand; a failed-login counter on all three.
Scheduling: scans in low-tariff hours, around 05:00 local; the weekly digest may also arrive at 05:00 (Monday).
Manual options: `scan all` (everything incl. OS, report only) and `scan <path>…` (specific files/folders, quarantine).

Shared interfaces (every task uses exactly these):

`clamav-scan` script, POSIX sh, one source of truth `Docker/antivirus/clamav/scan.sh` (fastpi repo), copied verbatim to beefy (`Docker/Antivirus/clamav/scan.sh`) and tower (`boot/config/scripts/clamav/scan.sh`):
- `scan.sh new` — files under `$SCAN_ROOTS` with mtime newer than `$STATE/last-run` (marker touched at start, moved to `last-run` only on success), excluding `*/quarantine/*`, `*/.snapshots/*`, `*/incomplete/*`, `*.part`, `*.!qB`; `find -xdev`; `clamscan --file-list -i --move=$QUARANTINE --max-filesize=4000M --max-scansize=4000M`. Tower variant uses `btrfs subvolume find-new` when `$SCAN_BTRFS=1` (generation stored in `$STATE/last-gen`), else the same find.
- `scan.sh all` — `clamscan -r -i` over `$SCAN_ROOTS` and `/host` (the host root mounted read-only), no move, report only.
- `scan.sh <path>…` — paths as seen in the container (`/scan/...` or `/host/...`), `--move` when under `$SCAN_ROOTS`, report only otherwise.
- Output: `$TEXTFILE/clamav.prom` with `clamav_last_run_timestamp_seconds{host,mode}`, `clamav_run_duration_seconds`, `clamav_files_listed`, `clamav_files_scanned`, `clamav_scan_errors`, `clamav_infected_last_run`, `clamav_infected_total` (monotonic, persisted in `$STATE/infected-total`), `clamav_signature_age_seconds`, `clamav_db_version`; `$STATE/last-infected.txt` (path TAB signature per hit); `$QUARANTINE/index.txt` (date, original path, signature). Exit 0 clean, 1 hits, 2 errors.
- Runs inside the existing `clamav-local` image (Alpine, clamscan + freshclam); `docker exec clamav /scan.sh …`. The container's entrypoint only runs freshclam now (watcher retired); healthcheck `pgrep freshclam`.

Alerts (fastpi, `Docker/grafana/prometheus/rules/antivirus.yml`): `MalwareFound` (`increase(clamav_infected_total[1d]) > 0`, warning, description quotes `last-infected` via the report-file mechanism used by image CVEs), `ClamavScanStale` (>3 d, info), `ClamavScanErrors` (>0 twice, info), `ClamavSignaturesStale` (>7 d, info). beefy/tower `.prom` files are pulled by `security_scan.py` (`av` group) into `clamav_<host>.prom` with the guarded/stale rule.

Task order: T1 → (T2, T3, T4 in parallel) → T5 → T6 docs. T7 (Cup on tower) can run with T1.
