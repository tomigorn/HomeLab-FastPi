# Watch history, ratings and recommendations (Ryot) — design

## Intent
The owner prunes seasons from Jellyfin to save disk and wants a memory that outlives the files: everything watched, a personal rating per title, and suggestions built from those ratings. Years later, when season 2 arrives, the old rating and history must still be there. Each household member has their own.

## Goals
- Watch history fills itself from Jellyfin (films, episodes), per user, keyed by TMDB/IMDb identity, independent of Jellyfin's item lifecycle.
- Rating (stars, optional text) in one place, reachable from the Holy Grail dashboard and from a link on Jellyfin web item pages.
- Recommendations: from the tracker's own ratings; on Jellyfin's home screen from what is on disk (LocalRecs plugin).
- Holy Grail (Authentik) is the only login; accounts created on first login.
- Always reachable (runs on fastpi), survives beefy sleeping.

## Non-goals / anti-goals
- No rating widget inside Jellyfin apps/TV; web gets only a link.
- No cloud tracker (no Trakt) for the main history. A later Trakt export/import may be offered by Ryot itself; not configured.
- No "will you like it" score drawn into Seerr or Jellyfin pages (later step).
- Must not wake beefy or spin its HDD; must not add noticeable RAM pressure on fastpi (measure; Ryot + Postgres budget ≤ 600 MiB RSS, else place on beefy and say so).

## Decided
- Tool: Ryot (self-hosted, GPL, OIDC, Jellyfin integration, ratings/reviews, recommendations). Name on the dashboard: "Tracker" (section Media, caption "Watch history & ratings"); the Jellyfin link text: "Rate in Tracker".
- Host: fastpi, new project `Docker/Ryot` (compose per repo template, Postgres sidecar, Traefik route `tracker.holy-grail.ch` with `authentik@file` + OIDC login into Ryot via a new Authentik OAuth2 provider/app `tracker`, provisioned config-as-code like `requests-login`).
- Jellyfin → Ryot: Jellyfin Webhook plugin (beefy) posting playback events to each user's Ryot integration URL; the builder maps Jellyfin users ↔ Ryot users (one webhook destination per user, filtered by Jellyfin user; document the "add a household member" steps).
- Jellyfin link: the Custom JavaScript (or equivalent script-injection) plugin on Jellyfin adds a "Rate in Tracker" link on film/episode pages that opens the matching Ryot page (by TMDB id; if Ryot has no direct TMDB deep link, a tiny redirect endpoint in the Ryot project resolves TMDB id → Ryot item via Ryot's API). Web only.
- LocalRecs plugin on Jellyfin, default settings, home-screen row.
- Ratings scale: Ryot's default (configurable per user); leave default.

## Left to the builder
Exact Ryot version/image digest, OIDC claim mapping, webhook event filter, backup of the Postgres DB (nightly dump into the existing backup pattern), smoke-test checks, README per repo rules, dashboard tile icon.

## Constraints
Repo rules of HomeLab-FastPi and HomeLab-BeefyServer (public repos, no secrets, commit style, tests first where there is code, docs in sync). Nothing pushed without the owner's say.
