# Give or remove access

Access to apps comes from **groups**. A group does not include another group: someone who should watch **and** request needs both.

## The groups

| Group | What it unlocks | How someone gets it |
|---|---|---|
| `streaming-users` | Jellyfin, watch history (Tracker), Report a problem | Automatic for every invited friend |
| `streaming-requesters` | Requests for films and series, audiobook requests | By hand |
| `streaming-admins` | Download tools (Radarr, Sonarr, Prowlarr, Bazarr, SABnzbd, qBittorrent) and admin rights in Jellyfin | By hand |
| `homelab-users` | Home Assistant, Grafana, UI mockups, activity | By hand |
| `homelab-admins` | All admin tools and this admin guide | By hand |
| `WG` | WG Chores (the flat's chore planner) | By hand, flatmates only |
| `czech` | Návody (step-by-step guides in Czech), later more in Czech; for the family | By hand |
| `jellyfin-beta-users` | Jellyfin Beta (paused) | By hand |
| `sso-travel-exempt` | No app: skips the "too far from the last sign-in" check (see below) | By hand, only for a trip |

## Add a person to a group

1. Open `https://sso.holy-grail.ch` and click **Admin interface**.
2. Go to **Directory** → **Groups**.
3. Click the group name.
4. Open the **Users** tab and click **Add existing user**.
5. Pick the person and click **Add**.

## Remove a person from a group

1. Go to **Directory** → **Groups** and click the group name.
2. Open the **Users** tab.
3. Tick the person and click **Remove**.

## Someone travelling is blocked at sign-in

The login works worldwide but blocks a sign-in that is too far from the person's last one to be a real trip ("Sign-in blocked"). Telegram also tells you about every sign-in from a country that person never used.

1. Check it really is them (ask by phone or chat).
2. Simplest: they connect the Holy Grail VPN and sign in again.
3. No VPN: add them to `sso-travel-exempt` (steps above). After the trip, remove them again.

!!! note "A tile is missing or still there?"
    The person logs out and in again. Then the dashboard shows the new tiles.

!!! warning "Be careful with the admin groups"
    `streaming-admins` and `homelab-admins` give a lot of power. Only add people you fully trust.
