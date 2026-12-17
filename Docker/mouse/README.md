# mouse
Torrent/usenet download stack (gluetun, qBittorrent, SABnzbd, MouseHole, port-updater, Rust: `port-updater/README.md`) plus the Samba file server.

VPN provider, country, servers and the expected exit ASN are private: `.env` (`VPN_SERVICE_PROVIDER`, `SERVER_COUNTRIES`, `SERVER_HOSTNAMES`, `VPN_EXPECTED_ORG`), placeholders in `.env.example`.

## Samba shares
The samba container mounts only the folders below; the qBittorrent/SABnzbd config dirs and the disk roots are not mounted. `wide links = no` on every share.

| Share | Path in container | Host path | Access | Users |
|---|---|---|---|---|
| `mouse` | `/srv/downloads/torrents` | `/mnt/seagate-red/qbittorrent/downloads` | rw | mouse |
| `mouse` | `/srv/downloads/usenet` | `/mnt/seagate-red/sabnzbd/config/Downloads` | rw | mouse |
| `admin_books` | `/mnt/seagate-black/library` | same | rw | mouse |
| `books` | `/mnt/seagate-black/library` | same | ro | books, mouse |
| `navod` | `/srv/navod` | `/home/pi/Navod` | rw | navod (tutorials, `../Navod`) |

The Audiobookshelf library is `library/audiobooks` (inside `admin_books`).

Connect: `\\fastpi\mouse`, `smb://fastpi.homelab/mouse` (same for `admin_books`, `books`, `navod`).

Host network, but smbd/nmbd, wsdd2 (Windows discovery) and avahi (`_smb._tcp`, Finder) only on `lo` + `eth0`, not on the Docker bridges. SMB2 minimum, encryption required (`server smb encrypt = required`). Global options go through `SAMBA_GLOBAL_CONFIG_*`: the image ignores most `SAMBA_CONF_*` names. Check: `mouse.samba-lan-only`.

## Web UIs (Holy Grail SSO, LAN + VPN only)
| App | URL | Group | Shell recovery |
|---|---|---|---|
| qBittorrent | https://qbittorrent-audiobooks.holy-grail.ch | `streaming-admins` | `ssh -L 8085:127.0.0.1:8085 fastpi`, login `admin` + `secrets/qbit_pass` |
| SABnzbd | https://sabnzbd-audiobooks.holy-grail.ch | `streaming-admins` | `ssh -L 8090:127.0.0.1:8090 fastpi`, SABnzbd login (username/password in `sabnzbd.ini`) |
| VPN status | https://vpn-status-mouse.holy-grail.ch | `homelab-admins` | `ssh -L 8087:127.0.0.1:8087 fastpi` |
| Prowlarr (audiobooks) | https://prowlarr-audiobooks.holy-grail.ch | `streaming-admins` | `docker exec prowlarr_mouse curl -s 127.0.0.1:9696/ping`; no other way in (gate below); config `/mnt/seagate-red/prowlarr/config` |

- Traefik reaches gluetun over `traefik_mouse` (internal, Traefik `10.24.25.3`, gluetun `10.24.25.2`). Routes: `Traefik/traefik/dynamic/{qbittorrent,sabnzbd,prowlarr}-audiobooks.yml`.
- gluetun allow-list by address (`gluetun/post-rules.txt`, plain INPUT rules, no custom chain: gluetun crashes parsing a jump to one): Traefik → 8080/8081/9697, importer `.5` → 8080/9697, host `.1` → 8080 (abr-bar-usage); everything else from `traefik_mouse` dropped. Counters: `docker exec gluetun_mouse iptables -L INPUT -n -v --line-numbers`.
- qBittorrent: auth bypass only for `10.24.25.3/32` (Options → WebUI), reverse-proxy support off.
- `sabnzbd.ini` (edit only while stopped): `local_ranges = 10.24.32.0/24, 192.168.1.0/24, 10.24.25.3/32, 10.24.5.5/32`, `host_whitelist` += `sabnzbd-audiobooks.holy-grail.ch`, `xff_trusted_hosts = 10.24.25.3/32` (5.2.0+: X-Forwarded-For only from Traefik) with `verify_xff_header = 1`, `[misc]` username/password set (SABnzbd login in front of the UI as a second layer; values only in the file).

## Prowlarr (audiobooks)
Indexer for AudioBookRequest (`Docker/Audiobook-Requests`), container `prowlarr_mouse` in gluetun's netns (MAM sees the VPN IP), uid 65054, listens on `127.0.0.1:9696` only, auth External (Holy Grail).

After a gluetun restart Prowlarr and the gate are left in the old, loopback-only netns (`/ping` on lo still answers): their healthcheck also needs `eth0` in `/proc/net/dev`, so they turn unhealthy and `autoheal-mouse` (every 5 min) restarts them into the new netns; compose restarts them with gluetun (`depends_on … restart: true`). The netns watch below does all five within a minute.

`prowlarr-gate` (nginx, uid 65057, same netns, `:9697`, `prowlarr-gate/nginx.conf`) is the only way in: Traefik (`10.24.25.3`, after Holy Grail) gets the UI; everyone else only `/api/` and download paths with the API key (403 otherwise; e.g. ABR, the importer pass-through, ABR's requests bar collector `abr-bar-usage`). Prowlarr 2.x has only Forms login (no Basic, no header login), so Holy Grail stays the one login and the gate replaces it for everyone else.

The netns neighbours (qBittorrent, SABnzbd, Mousehole) cannot skip the gate: `gluetun/post-rules.txt` (mounted at `/iptables/post-rules.txt`) rejects `lo` → `:9696` for every uid except the gate (65057) and Prowlarr (65054). Check: `docker exec qbittorrent_mouse curl -s -o /dev/null -w '%{http_code}' 127.0.0.1:9696/ping` → `000`.

| What | Value |
|---|---|
| Config as code | `sudo python3 scripts/prowlarr-setup.py` (idempotent), check only: `--check` (smoke test runs it) |
| MyAnonamouse | own session `secrets/mam_prowlarr_id`, search type active, English + German, **UseFreeleechWedge on** (owner 2026-10-26: `fl=1` only on grabs not free already), no RSS, saved with `forceSave` (no test search) |
| New MAM session (2026-12-16: the old one was rejected from 2026-12-06, every audiobook search found nothing for 10 days) | owner: MAM → Preferences → Security → new session, **ASN-locked** (VPN exit and ASN: `mousehole`'s `/srv/mousehole/state.json` `lastMamContact`); `install -m 0600 /dev/stdin /home/pi/Projects/Docker/mouse/secrets/mam_prowlarr_id`; `sudo python3 Docker/mouse/scripts/prowlarr-setup.py`. **Then clear Prowlarr's cache**, else it keeps sending the old cookie and stays paused: back up `prowlarr.db` (`sqlite3 … ".backup …"`), `docker stop prowlarr_mouse`, `UPDATE IndexerStatus SET Cookies=NULL, CookiesExpirationDate=NULL, DisabledTill=NULL, EscalationLevel=0 WHERE ProviderId=1;`, `docker start prowlarr_mouse`; test: a Prowlarr search for a known title returns MAM results |
| Download client | qBittorrent `127.0.0.1:8080`, category `abr` (saved in `/downloads/complete`: the category save path only applies with automatic torrent management) |
| Seeding | no global and no `abr` share limit = seed forever (MAM: 72 h within 30 days, ratio 1.0); `--check` fails if one appears |
| Disk I/O | qBittorrent `disk_io_type` 2 = POSIX-compliant (set by the setup, takes a qBittorrent restart; `--check` fails on another type). Memory-mapped I/O (the default) kept the container at its 512 MB limit: ~38 MB/s re-reads from seagate-red for 0.1 MB/s download, the disk at 100 %, Prowlarr's database (same disk) locked and ABR's searches timing out (2026-12-17); after the switch 15 MB/s |
| Unlisted MAM endpoint | Prowlarr calls `/jsonLoad.php` ≤ 1×/h (VIP check), owner-approved 2026-10-26 |
| AudioBookBay | not in Prowlarr's indexer list (removed upstream); ABR cannot use it |
| Tests | `python3 -m unittest discover -s Docker/mouse/scripts` |
| After an image bump | `sudo python3 scripts/prowlarr-setup.py --check` |

## netns watch (gluetun restarts)
Containers sharing gluetun's netns (`network_mode: service:gluetun`) keep the old, dead one when gluetun restarts outside compose or port-updater (crash, autoheal, `docker restart`): no network, no leak. `mouse-netns-watch.timer` fixes that.

| What | Value |
|---|---|
| How | every 30 s `scripts/netns-watch.py`: when gluetun runs and is healthy, each running `mouse` container whose `/proc/<pid>/ns/net` differs from gluetun's is restarted; nothing while gluetun is down or starting |
| Limits | 2 restarts per container, 60 s apart, counted in the state file before each restart (a killed or timed-out run still counts); still outside → one Telegram (`_global/scripts/oob-alert.sh`), no more restarts until it is back; a container joined to a removed gluetun → alert only (`docker compose up -d <service>`) |
| Units | `systemd/mouse-netns-watch.{service,timer}`, user pi + docker group, only `CAP_SYS_PTRACE` (reads other uids' netns), state `/var/lib/mouse-netns-watch/state.json` |
| Install | `sudo install -m 0644 systemd/mouse-netns-watch.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now mouse-netns-watch.timer` |
| Look | `sudo python3 scripts/netns-watch.py --check`, `journalctl -u mouse-netns-watch -n 20` |
| Drill 2026-11-15 | `docker restart gluetun_mouse`: healthy after 9 s, all five restarted from +11 s, back with VPN egress at +28 s |
| Tests | `python3 -m unittest discover -s Docker/mouse/scripts` |

## MAM watch (indexer down for more than 6 h)
Prowlarr pauses an indexer that keeps failing (`IndexerStatus` disabled-till, escalation), so a rejected MAM session went unnoticed from 2026-12-06 to 12-16. `mouse-mam-watch.timer` tells you.

| What | Value |
|---|---|
| How | every 10 min `scripts/mam-watch.py`: MyAnonamouse is down when the indexer is missing or off, paused (disabled till), at failure level > 0 or has an initial failure; down since = Prowlarr's initial failure, else the first pass that saw it |
| Alert | one Telegram (`_global/scripts/notify.sh action`) once down for more than 6 h, naming the fix: the "New MAM session" row above (renew the session, clear Prowlarr's cache); no repeat until it recovered, then one "is back" note; Prowlarr unreachable = unknown, nothing changes |
| Units | `systemd/mouse-mam-watch.{service,timer}`, user pi + docker group, no capabilities (API key read through `docker exec prowlarr_mouse`), state `/var/lib/mouse-mam-watch/state.json` |
| Install | `sudo install -m 0644 systemd/mouse-mam-watch.* /etc/systemd/system/ && sudo systemctl daemon-reload && sudo systemctl enable --now mouse-mam-watch.timer` |
| Look | `python3 scripts/mam-watch.py --check` (live, sends nothing), `journalctl -u mouse-mam-watch -n 20` |
| Try the alert | `python3 scripts/mam-watch.py --fixture <json> --state <tmp file> --now <epoch>`: prints the message, sends nothing |
| Tests | `python3 -m unittest discover -s Docker/mouse/scripts` |

Why gluetun restarted on 2026-11-07 19:11: The VPN provider's NAT-PMP answered "connection refused" (it does every few days); gluetun then removed its port rule, parsed INPUT, hit the jump to the custom chain `MOUSE-TRAEFIK` and crashed (crashes until 2026-11-09 00:51). Fixed by the plain INPUT rules in `gluetun/post-rules.txt` (2026-11-09); the eth0/eth1 swap after that restart is why the rules go by address (2026-11-07). The Traefik recreate 14 s earlier was most likely a coincidence: the same NAT-PMP error came on 11-11 and 11-15 without any Traefik change.
