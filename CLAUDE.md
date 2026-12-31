# HomeLab-FastPi
Everything that runs on fastpi: Docker stacks under `Docker/`, server docs under `Server/`, scripts. The repo is public: no secrets, no mail addresses, no real names (exception, owner 2026-12-24: room names with first names, e.g. `Schlafzimmer Tomas`, stay as they are).

## Git commits
- `Project Name: short description`. The project is the folder or service changed, written as it is normally written: `Traefik: add Dashy route`, `WireguardVPN: remove old network`, `Global: smoke-test …` for `Docker/_global`. Several projects: `Traefik, Authentik: …`.

## Code
- Everything self-written is Rust by default (services, sidecars, scripts beyond a few lines of shell).

## Docs
- Roadmap `docs/roadmap.md`, specs `docs/specs/` (finished: `docs/specs/archive/`), plans `docs/plans/`, all committed and public: no secrets, open weaknesses or friends' names (those go to the private notes). `docs/working/progress.md` stays uncommitted.

## Docker projects (`Docker/`)
- One folder per project, named as normally written (PascalCase, `Portainer-Agent`). `COMPOSE_PROJECT_NAME` in `.env` is that name in lowercase (Compose rejects uppercase).
- The sample files in `Docker/` are the template. Every project has these four files:
  - `docker-compose.yaml`: the sectioned layout with banner blocks for Services, Networks, Volumes and a `# NAME` banner above each service.
  - `.env.example`: identical to `.env` except secret values are blank (passwords, tokens, hashes, API keys). Same variables, order and comments, non-secret values verbatim. Starts with `COMPOSE_PROJECT_NAME=`.
  - `.env`: the real values, gitignored.
  - `.gitignore`: ignores `.env` and every sensitive file or folder, per the sample.
- Traefik config lives in `Docker/Traefik/traefik/dynamic/` and hot-reloads; Traefik fails closed, so check `docker logs traefik` after every change. `local-networks@file` is the single definition of "home + VPN"; `authentik@file` is the login gate.
- Every container gets a fixed IP (`ipv4_address`) on every network it joins, never a dynamic one: a dynamic app took Traefik's pinned IP at boot (outage 2026-11-24).
- After changes: `Docker/_global/scripts/smoke-test.sh` must stay green.
- Moving or closing an address or port: find every caller by the host and by the port separately (code builds URLs from parts, e.g. `CUP_URL` + path), and give each caller a test tied to the compose `ports:` line; a missed caller broke the security scan for 8 days (2026-12-23).
- A config reload signal goes through `docker exec <c> kill -<SIG> 1`, never `docker kill -s`: that flags the container as manually stopped and Docker does not start it at boot.
- A Tech Stack entry (`Docker/Tech-Radar/radar/`) follows `Docker/Tech-Radar/README.md` "Writing entries": hard facts at a glance, AI models compared with Claude incl. cost, numbers from the AI-Server benchmarks.
- A change friends see (Jellyfin, Requests, audiobooks, login, …) gets the friends' wiki too: What's new entry + detail page, rules in `Docker/Wiki/README.md` "Rules", then `Docker/Wiki/build.sh`.
- One-off test containers (promtool, pytest in an image, …) only through `bash /usr/local/libexec/fastpi/ctest.sh` (root-owned copy of `Docker/_global/scripts/ctest.sh`; no network, read-only, no prompt), never a bare `docker run`.

## Project review checklist (`Docker/_global/checklist.md`)
- Columns: `Project | Reviewed | Deployed | Image / Tag Version | my update performed date | Tag`.
- A new project gets a row with `❌` in Reviewed and Deployed and the other columns empty.
- Never set a `✅` and never fill the version, date or tag columns on your own; only when I say so.
