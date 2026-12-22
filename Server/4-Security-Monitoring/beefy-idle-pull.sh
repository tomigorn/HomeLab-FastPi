#!/usr/bin/env bash
# Copy beefy's idle-watcher metrics into the node-exporter textfile dir; remove them when beefy is down or sends nothing valid. Never wakes beefy (beefy-direct).
# Also copies the weekly database restore test result (db_restore_test_*, kept while beefy sleeps) and the queue-watchdog digest events (daily digest), the storage figures (storage.prom), the SSD->HDD mover result (mover.prom), SMART (smart-exporter), the request/download/indexer figures, retention and library sizes (media-metrics) and the Jellyfin popular job (jf_popular_*, optional), the Jellyfin playback watch (jellyfin_playback_*), the repo-vs-live drift counts (drift_*, `repo_drift_beefy.prom`), the OS update report (os_updates_*, `os_updates_beefy.prom`), the titles leaving the server within 7 days (beefy_retention_leaving_*, `beefy_retention_leaving.prom`, daily digest), the monthly transcode limits (beefy_transcode_limit_*, `beefy_transcode_limits.prom`, digest; also into /var/lib/beefy-transcode-limits for the Activity page), the weekly version bump (version_bump_*, `version_bump_beefy.prom`, digest) and the Docker engine update (docker_engine_update_*, `docker_engine_update_beefy.prom`, digest); those copies stay while beefy sleeps (nothing changes while it is off), their series carry their own timestamps.
# The job heartbeat (job_heartbeat_beefy.prom, JobHeartbeatStale / SystemdUnitFailed for beefy's timers) is removed like the idle file while beefy is down: a kept copy would read as stale. So is the night downloads file (beefy_night_downloads.prom, SabnzbdPausedAtNight): a kept "paused since" would alert all day.
# Each copy is validated: only that file's metric names, any host label must be beefy, families fastpi writes too (smart_*, indexer_*) need host="beefy"; one bad line rejects the whole file (old copy kept), so a compromised beefy cannot shadow fastpi's own series.
set -u
DEST=${DEST:-/var/lib/node-exporter/textfile/beefy_idle.prom}
SRC=${SRC:-/run/beefy-idle.prom}
WD_DEST=${WD_DEST:-/var/lib/node-exporter/textfile/beefy_watchdog.prom}
WD_SRC=${WD_SRC:-/home/buntu/.local/state/movie-downloads/watchdog-digest.prom}
ST_DEST=${ST_DEST:-/var/lib/node-exporter/textfile/beefy_storage.prom}
ST_SRC=${ST_SRC:-/home/buntu/.local/state/indexer-bar/storage.prom}
MV_DEST=${MV_DEST:-/var/lib/node-exporter/textfile/beefy_mover.prom}
MV_SRC=${MV_SRC:-/var/lib/beefy-mover/mover.prom}
SM_DEST=${SM_DEST:-/var/lib/node-exporter/textfile/smart_beefy.prom}
SM_SRC=${SM_SRC:-/var/lib/smart-exporter/smart_beefy.prom}
MM_DEST=${MM_DEST:-/var/lib/node-exporter/textfile/beefy_media.prom}
MM_SRC=${MM_SRC:-/home/buntu/.local/state/movie-downloads/media-metrics.prom}
JP_DEST=${JP_DEST:-/var/lib/node-exporter/textfile/beefy_jellyfin_popular.prom}
JP_SRC=${JP_SRC:-/home/buntu/.local/state/jellyfin-popular.prom}
PB_DEST=${PB_DEST:-/var/lib/node-exporter/textfile/beefy_playback.prom}
PB_SRC=${PB_SRC:-/home/buntu/.local/state/jellyfin-playback/playback.prom}
HB_DEST=${HB_DEST:-/var/lib/node-exporter/textfile/job_heartbeat_beefy.prom}
HB_SRC=${HB_SRC:-/home/buntu/.local/state/job-heartbeat/job_heartbeat.prom}
DR_DEST=${DR_DEST:-/var/lib/node-exporter/textfile/repo_drift_beefy.prom}
DR_SRC=${DR_SRC:-/home/buntu/.local/state/repo-drift/drift.prom}

OU_DEST=${OU_DEST:-/var/lib/node-exporter/textfile/os_updates_beefy.prom}
OU_SRC=${OU_SRC:-/var/lib/os-updates/os_updates.prom}

RL_DEST=${RL_DEST:-/var/lib/node-exporter/textfile/beefy_retention_leaving.prom}
RL_SRC=${RL_SRC:-/home/buntu/.local/state/movie-downloads/retention-leaving.prom}

TL_DEST=${TL_DEST:-/var/lib/node-exporter/textfile/beefy_transcode_limits.prom}
TL_SRC=${TL_SRC:-/var/lib/transcode-limits/limits.prom}
# the Activity container reads this folder (its Watching marks)
TL_COPY=${TL_COPY:-/var/lib/beefy-transcode-limits/beefy_transcode_limits.prom}

VB_DEST=${VB_DEST:-/var/lib/node-exporter/textfile/version_bump_beefy.prom}
VB_SRC=${VB_SRC:-/var/lib/auto-update/textfile/version_bump.prom}
EU_DEST=${EU_DEST:-/var/lib/node-exporter/textfile/docker_engine_update_beefy.prom}
EU_SRC=${EU_SRC:-/var/lib/os-updates/docker_engine_update.prom}

ND_DEST=${ND_DEST:-/var/lib/node-exporter/textfile/beefy_night_downloads.prom}
ND_SRC=${ND_SRC:-/home/buntu/.local/state/movie-downloads/night-downloads.prom}
RT_DEST=${RT_DEST:-/var/lib/node-exporter/textfile/beefy_restore_test.prom}
RT_SRC=${RT_SRC:-/var/lib/beefy-restore-test/restore-test.prom}

RJ_DEST=${RJ_DEST:-/var/lib/node-exporter/textfile/beefy_pull.prom}
REJECTED=()

MAX_BYTES=${MAX_BYTES:-262144}

# valid <file> <allowed names> <shared names>: every line is a sample, HELP/TYPE or comment of an allowed metric; any host label is "beefy"; shared names (families fastpi writes too) need host="beefy" and no HELP/TYPE
valid() {
    [[ $(stat -c %s "$1") -le $MAX_BYTES ]] || return 1
    awk -v allow="^($2)\$" -v shared="^($3)\$" '
        BEGIN { name = "^[a-zA-Z_:][a-zA-Z0-9_:]*"; lbl = "^[a-zA-Z_][a-zA-Z0-9_]*=\"([^\"\\\\]|\\\\.)*\""
                num = "^[-+]?([0-9]+(\\.[0-9]*)?([eE][-+]?[0-9]+)?|\\.[0-9]+([eE][-+]?[0-9]+)?|NaN|[-+]?Inf)$" }
        function fail(   n) { n = ($1 == "#") ? $3 : $0; sub(/[{ ].*/, "", n); print "  refused at " substr(n, 1, 80) > "/dev/stderr"; bad = 1; exit }
        /^[ \t]*$/ { next }
        /^# (HELP|TYPE) / { if ($3 !~ allow || $3 ~ shared) fail(); next }
        /^#/ { next }
        {
            line = $0
            if (!match(line, name)) fail()
            metric = substr(line, 1, RLENGTH); line = substr(line, RLENGTH + 1)
            if (metric !~ allow) fail()
            hosts = 0; host = ""
            if (substr(line, 1, 1) == "{") {
                line = substr(line, 2)
                while (substr(line, 1, 1) != "}") {
                    if (!match(line, lbl)) fail()
                    pair = substr(line, 1, RLENGTH); line = substr(line, RLENGTH + 1)
                    if (pair ~ /^host=/) { hosts++; host = pair }
                    if (substr(line, 1, 1) == ",") line = substr(line, 2)
                    else if (substr(line, 1, 1) != "}") fail()
                }
                line = substr(line, 2)
            }
            if (hosts > 1 || (hosts == 1 && host != "host=\"beefy\"")) fail()
            if (metric ~ shared && hosts != 1) fail()
            n = split(line, f, /[ \t]+/)
            if (f[1] != "" || n < 2 || n > 3 || f[2] !~ num || (n == 3 && f[3] !~ /^-?[0-9]+$/)) fail()
        }
        END { exit bad }' "$1"
}

# fetch <remote file> <dest> <required line prefix> <allowed names> [<shared names>]: replace dest only with a valid copy
fetch() {
    local tmp
    tmp=$(mktemp "$2.XXXXXX") || return 1
    if ! ssh -o BatchMode=yes -o ConnectTimeout=5 "${HOST:-beefy-direct}" "head -c $((MAX_BYTES + 1)) $1" > "$tmp" 2>/dev/null; then
        rm -f "$tmp"
        return 1
    fi
    if grep -q "^$3" "$tmp" && valid "$tmp" "$4" "${5:-^\$}"; then
        chmod 0644 "$tmp"
        mv "$tmp" "$2"
    else
        echo "rejected ${1##*/}, the old copy stays" >&2
        REJECTED+=("${1##*/}")
        rm -f "$tmp"
        return 1
    fi
}

# beefy_pull_rejected{file} for the alert BeefyPullRejected; kept while beefy is down
report() {
    local tmp f
    tmp=$(mktemp "$RJ_DEST.XXXXXX") || return 1
    { for f in "${REJECTED[@]}"; do echo "beefy_pull_rejected{file=\"$f\"} 1"; done
      echo "beefy_pull_files_rejected ${#REJECTED[@]}"; } > "$tmp"
    chmod 0644 "$tmp"
    mv "$tmp" "$RJ_DEST"
}

fetch "$SRC" "$DEST" 'beefy_idle_busy{' 'beefy_idle_[a-z_]+|beefy_boot_time_seconds' || { rm -f "$DEST" "$HB_DEST" "$ND_DEST"; (( ${#REJECTED[@]} )) && report; exit 0; }
fetch "$WD_SRC" "$WD_DEST" 'beefy_watchdog_digest_updated_timestamp_seconds ' 'beefy_watchdog_[a-z_]+' || true
fetch "$ST_SRC" "$ST_DEST" 'beefy_storage_updated_timestamp_seconds ' 'beefy_(storage|nvme)_[a-z_]+' || true
fetch "$MV_SRC" "$MV_DEST" 'beefy_mover_last_run_timestamp_seconds ' 'beefy_mover_[a-z_]+|beefy_disk_smart_raw' || true
fetch "$SM_SRC" "$SM_DEST" 'smart_exporter_last_run_timestamp_seconds{' 'smart_[a-z_]+' 'smart_[a-z_]+' || true
fetch "$MM_SRC" "$MM_DEST" 'beefy_media_metrics_updated_timestamp_seconds ' 'beefy_(downloads_[a-z_]+|import_chain_[a-z_]+|requests|request_badges|media_metrics_[a-z_]+|retention_[a-z0-9_]+|library_[a-z_]+)|indexer_(used|limit|bar_[a-z_]+)' 'indexer_[a-z_]+' || true
fetch "$JP_SRC" "$JP_DEST" 'jf_popular_last_run_timestamp_seconds ' 'jf_popular_[a-z_]+' || true
fetch "$PB_SRC" "$PB_DEST" 'jellyfin_playback_watch_last_poll_timestamp_seconds ' 'jellyfin_playback_[a-z0-9_]+' || true
fetch "$DR_SRC" "$DR_DEST" 'drift_last_run_timestamp_seconds{host="beefy"} ' 'drift_(items|collect_errors|last_run_timestamp_seconds)' 'drift_(items|collect_errors|last_run_timestamp_seconds)' || true
fetch "$HB_SRC" "$HB_DEST" 'systemd_job_updated_timestamp_seconds{host="beefy"} ' 'systemd_job_[a-z_]+|systemd_unit_failed' 'systemd_job_[a-z_]+|systemd_unit_failed' || true
fetch "$OU_SRC" "$OU_DEST" 'os_updates_run_ok{host="beefy"} ' 'os_updates_[a-z_]+' 'os_updates_[a-z_]+' || true
fetch "$RL_SRC" "$RL_DEST" 'beefy_retention_leaving_updated_timestamp_seconds ' 'beefy_retention_leaving_(info|titles|updated_timestamp_seconds)' || true
fetch "$TL_SRC" "$TL_DEST" 'beefy_transcode_limit_run_timestamp_seconds ' 'beefy_transcode_limit_[a-z_]+' || true
if [[ -f $TL_DEST ]] && ! cmp -s "$TL_DEST" "$TL_COPY"; then
    install -m 0644 "$TL_DEST" "$TL_COPY.tmp" && mv "$TL_COPY.tmp" "$TL_COPY"
fi
fetch "$VB_SRC" "$VB_DEST" 'version_bump_last_run_timestamp_seconds{host="beefy"} ' 'version_bump_[a-z_]+' 'version_bump_[a-z_]+' || true
fetch "$EU_SRC" "$EU_DEST" 'docker_engine_update_last_run_timestamp_seconds{host="beefy"} ' 'docker_engine_update_[a-z_]+' || true
fetch "$ND_SRC" "$ND_DEST" 'beefy_night_downloads_updated_timestamp_seconds ' 'beefy_night_downloads_[a-z_]+' || true
fetch "$RT_SRC" "$RT_DEST" 'db_restore_test_run_timestamp_seconds{host="beefy"} ' 'db_restore_test_[a-z_]+' 'db_restore_test_[a-z_]+' || true
report
