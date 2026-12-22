#!/usr/bin/env bash
# Runs beefy-idle-pull.sh against a fake ssh. Usage: ./test_beefy_idle_pull.sh
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }

cat > "$T/ssh" <<'STUB'
#!/usr/bin/env bash
[[ -n ${FAKE_DOWN:-} ]] && exit 255
case "${*: -1}" in
  "head -c 262145 /run/beefy-idle.prom") cat "$FAKE_ID" ;;
  "head -c 262145 /home/buntu/.local/state/movie-downloads/watchdog-digest.prom") cat "$FAKE_WD" ;;
  "head -c 262145 /home/buntu/.local/state/indexer-bar/storage.prom") cat "$FAKE_ST" ;;
  "head -c 262145 /var/lib/beefy-mover/mover.prom") cat "$FAKE_MV" ;;
  "head -c 262145 /var/lib/smart-exporter/smart_beefy.prom") cat "$FAKE_SM" ;;
  "head -c 262145 /home/buntu/.local/state/movie-downloads/media-metrics.prom") cat "$FAKE_MM" ;;
  "head -c 262145 /home/buntu/.local/state/jellyfin-popular.prom") cat "$FAKE_JP" ;;
  "head -c 262145 /home/buntu/.local/state/jellyfin-playback/playback.prom") cat "$FAKE_PB" ;;
  "head -c 262145 /home/buntu/.local/state/job-heartbeat/job_heartbeat.prom") cat "$FAKE_HB" ;;
  "head -c 262145 /var/lib/beefy-restore-test/restore-test.prom") cat "$FAKE_RT" ;;
  "head -c 262145 /home/buntu/.local/state/repo-drift/drift.prom") cat "$FAKE_DR" ;;
  "head -c 262145 /var/lib/os-updates/os_updates.prom") cat "$FAKE_OU" ;;
  "head -c 262145 /home/buntu/.local/state/movie-downloads/retention-leaving.prom") cat "$FAKE_RL" ;;
  "head -c 262145 /var/lib/transcode-limits/limits.prom") cat "$FAKE_TL" ;;
  "head -c 262145 /var/lib/auto-update/textfile/version_bump.prom") cat "$FAKE_VB" ;;
  "head -c 262145 /var/lib/os-updates/docker_engine_update.prom") cat "$FAKE_EU" ;;
  "head -c 262145 /home/buntu/.local/state/movie-downloads/night-downloads.prom") cat "$FAKE_ND" ;;
  *) exit 1 ;;
esac
STUB
chmod +x "$T/ssh"
printf '%s\n' '# TYPE beefy_idle_busy gauge' 'beefy_idle_busy{reason="ssh"} 1' 'beefy_boot_time_seconds 1700000000' > "$T/id"
printf '%s\n' '# TYPE beefy_watchdog_digest_updated_timestamp_seconds gauge' 'beefy_watchdog_digest_updated_timestamp_seconds 100' > "$T/wd"
printf '%s\n' 'beefy_storage_avail_bytes{branch="ssd"} 5' 'beefy_nvme_avail_bytes 6' 'beefy_storage_updated_timestamp_seconds 200' > "$T/st"
printf '%s\n' 'beefy_mover_last_run_success 1' 'beefy_mover_last_run_timestamp_seconds 300' > "$T/mv"
printf '%s\n' 'smart_standby{host="beefy",disk="hdd-cold"} 1' 'smart_exporter_last_run_timestamp_seconds{host="beefy"} 400' > "$T/sm"
printf '%s\n' 'beefy_requests{state="total"} 4' 'indexer_used{host="beefy",indexer="Some \"Name\"",kind="searches"} 3' 'beefy_import_chain_gave_up_total 0' 'beefy_retention_leaving_7d 0' 'beefy_retention_bytes{state="temporary"} 7' 'beefy_library_bytes{kind="movie",quality="4k_hdr",tier="ssd"} 9' 'beefy_media_metrics_updated_timestamp_seconds 500' > "$T/mm"
printf '%s\n' 'jf_popular_last_run_timestamp_seconds 600' > "$T/jp"
printf '%s\n' 'jellyfin_playback_active{method="DirectPlay"} 1' 'jellyfin_playback_incidents_total{kind="stall",client="TV"} 2' 'jellyfin_playback_plays_24h{method="video"} 1' 'jellyfin_playback_converted_info{user="jane",client="Jellyfin Web",device="Safari iPhone",title="Some \"Show\" S01E02",method="video",reasons="ContainerNotSupported,VideoCodecTagNotSupported",hdr_to_sdr="yes",started="1700000000"} 1' 'jellyfin_playback_watch_last_poll_timestamp_seconds 700' > "$T/pb"
printf '%s\n' 'systemd_job_last_result{host="beefy",scope="user",unit="retention.service"} 0' 'systemd_unit_failed{host="beefy",scope="system",unit="x.service"} 1' 'systemd_job_host_boot_time_seconds{host="beefy"} 1700000000' 'systemd_job_updated_timestamp_seconds{host="beefy"} 800' > "$T/hb"
printf '%s\n' 'drift_items{host="beefy",kind="compose"} 4' 'drift_items{host="beefy",kind="unit"} 0' 'drift_collect_errors{host="beefy",kind="compose"} 0' 'drift_last_run_timestamp_seconds{host="beefy"} 900' > "$T/dr"
export DR_DEST="$T/dr.prom" FAKE_DR="$T/dr"
printf '%s\n' 'os_updates_run_ok{host="beefy"} 1' 'os_updates_last_run_timestamp_seconds{host="beefy"} 1100' 'os_updates_held{host="beefy",reason="engine",packages="docker-ce 5:29.10.1"} 1' > "$T/ou"
export OU_DEST="$T/ou.prom" FAKE_OU="$T/ou"
printf '%s\n' '# TYPE beefy_retention_leaving_info gauge' 'beefy_retention_leaving_info{key="movie/1",title="Some \"Film\" (2024)",delete_on="2026-12-07"} 1' 'beefy_retention_leaving_titles 1' 'beefy_retention_leaving_updated_timestamp_seconds 1200' > "$T/rl"
export RL_DEST="$T/rl.prom" FAKE_RL="$T/rl"
printf '%s\n' 'beefy_transcode_limit_streams{part="hdr"} 2' 'beefy_transcode_limit_bottleneck_info{part="hdr",bottleneck="GPU"} 1' 'beefy_transcode_limit_run_timestamp_seconds 1300' 'beefy_transcode_limit_run_result{result="ok",reason=""} 1' > "$T/tl"
mkdir -p "$T/activity"
export TL_DEST="$T/tl.prom" TL_COPY="$T/activity/beefy_transcode_limits.prom" FAKE_TL="$T/tl"
export PB_DEST="$T/pb.prom" FAKE_PB="$T/pb" HB_DEST="$T/hb.prom" FAKE_HB="$T/hb"
printf '%s\n' 'version_bump_result{host="beefy",project="Jellyfin",kind="tag",name="jellyfin/jellyfin",from="10.11.2",to="11.0.0",age_days="9",result="major",where="Jellyfin/docker-compose.yaml: docker-compose.yaml line 9"} 1' 'version_bump_registry_auth{host="beefy",mode="anonymous"} 1' 'version_bump_last_run_timestamp_seconds{host="beefy"} 1400' > "$T/vb"
printf '%s\n' '# TYPE docker_engine_update_result gauge' 'docker_engine_update_result{host="beefy",result="updated",from="29.10.1",to="29.10.2"} 1' '# TYPE docker_engine_update_last_run_timestamp_seconds gauge' 'docker_engine_update_last_run_timestamp_seconds{host="beefy"} 1500' > "$T/eu"
export VB_DEST="$T/vb.prom" FAKE_VB="$T/vb" EU_DEST="$T/eu.prom" FAKE_EU="$T/eu"
export FAKE_ID="$T/id" SM_DEST="$T/sm.prom" MM_DEST="$T/mm.prom" JP_DEST="$T/jp.prom" FAKE_SM="$T/sm" FAKE_MM="$T/mm" FAKE_JP="$T/jp"
export PATH="$T:$PATH" DEST="$T/idle.prom" WD_DEST="$T/wd.prom" FAKE_WD="$T/wd" ST_DEST="$T/st.prom" MV_DEST="$T/mv.prom" FAKE_ST="$T/st" FAKE_MV="$T/mv"
printf '%s\n' 'beefy_night_downloads_updated_timestamp_seconds 1600' 'beefy_night_downloads_sab_paused_since_timestamp_seconds 1550' > "$T/nd"
export ND_DEST="$T/nd.prom" FAKE_ND="$T/nd" RJ_DEST="$T/rj.prom"
S="$HERE/beefy-idle-pull.sh"

"$S"
grep -q beefy_idle_busy "$T/idle.prom" && ok "idle metrics copied" || bad "idle metrics copied"
grep -q 'beefy_watchdog_digest_updated_timestamp_seconds 100' "$T/wd.prom" && ok "watchdog digest copied" || bad "watchdog digest copied"
[[ $(stat -c %a "$T/wd.prom") == 644 ]] && ok "watchdog file 0644" || bad "watchdog file 0644"
grep -q 'beefy_storage_updated_timestamp_seconds 200' "$T/st.prom" && ok "storage metrics copied" || bad "storage metrics copied"
grep -q 'beefy_mover_last_run_timestamp_seconds 300' "$T/mv.prom" && ok "mover metrics copied" || bad "mover metrics copied"
[[ $(stat -c %a "$T/st.prom") == 644 && $(stat -c %a "$T/mv.prom") == 644 ]] && ok "storage and mover files 0644" || bad "storage and mover files 0644"

grep -q 'timestamp_seconds{host="beefy"} 400' "$T/sm.prom" && ok "smart metrics copied" || bad "smart metrics copied"
grep -q 'beefy_media_metrics_updated_timestamp_seconds 500' "$T/mm.prom" && ok "media metrics copied" || bad "media metrics copied"
grep -q '^beefy_retention_leaving_7d 0' "$T/mm.prom" && grep -q '^beefy_library_bytes{kind="movie",quality="4k_hdr",tier="ssd"} 9' "$T/mm.prom" && ok "media retention and library sizes copied" || bad "media retention and library sizes copied"
grep -q 'jf_popular_last_run_timestamp_seconds 600' "$T/jp.prom" && ok "popular metrics copied" || bad "popular metrics copied"
grep -q 'jellyfin_playback_watch_last_poll_timestamp_seconds 700' "$T/pb.prom" && ok "playback metrics copied" || bad "playback metrics copied"
grep -q '^jellyfin_playback_plays_24h{method="video"} 1' "$T/pb.prom" && grep -q '^jellyfin_playback_converted_info{user="jane"' "$T/pb.prom" && ok "playback plays and conversions copied" || bad "playback plays and conversions copied"

grep -q '^systemd_unit_failed{host="beefy",scope="system",unit="x.service"} 1' "$T/hb.prom" && grep -q 'systemd_job_updated_timestamp_seconds{host="beefy"} 800' "$T/hb.prom" && ok "job heartbeat copied" || bad "job heartbeat copied"

grep -q '^drift_items{host="beefy",kind="compose"} 4' "$T/dr.prom" && grep -q 'drift_last_run_timestamp_seconds{host="beefy"} 900' "$T/dr.prom" && ok "drift metrics copied" || bad "drift metrics copied"
grep -q '^os_updates_held{host="beefy",reason="engine",packages="docker-ce 5:29.10.1"} 1' "$T/ou.prom" && ok "OS update metrics copied" || bad "OS update metrics copied"
grep -q '^beefy_retention_leaving_info{key="movie/1",title="Some \\"Film\\" (2024)",delete_on="2026-12-07"} 1' "$T/rl.prom" && grep -q 'beefy_retention_leaving_updated_timestamp_seconds 1200' "$T/rl.prom" && ok "titles leaving soon copied" || bad "titles leaving soon copied"
grep -q '^beefy_transcode_limit_streams{part="hdr"} 2' "$T/tl.prom" && grep -q 'beefy_transcode_limit_run_timestamp_seconds 1300' "$T/tl.prom" && ok "transcode limits copied" || bad "transcode limits copied"
grep -q '^version_bump_result{host="beefy",project="Jellyfin".*result="major"' "$T/vb.prom" && grep -q 'version_bump_last_run_timestamp_seconds{host="beefy"} 1400' "$T/vb.prom" && ok "version bump results copied" || bad "version bump results copied"
grep -q '^docker_engine_update_result{host="beefy",result="updated",from="29.10.1",to="29.10.2"} 1' "$T/eu.prom" && grep -q 'last_run_timestamp_seconds{host="beefy"} 1500' "$T/eu.prom" && ok "engine update result copied" || bad "engine update result copied"
cmp -s "$T/tl.prom" "$T/activity/beefy_transcode_limits.prom" && [[ $(stat -c %a "$T/activity/beefy_transcode_limits.prom") == 644 ]] && ok "transcode limits also in the Activity folder, 0644" || bad "transcode limits also in the Activity folder, 0644"

printf '%s\n' 'db_restore_test_run_timestamp_seconds{host="beefy"} 1000' 'db_restore_test_ok{host="beefy",db="seerr",engine="sqlite"} 1' 'db_restore_test_last_success_timestamp_seconds{host="beefy",db="seerr",engine="sqlite"} 1000' > "$T/rt"
export RT_DEST="$T/rt.prom" FAKE_RT="$T/rt"
"$S"
grep -q '^db_restore_test_ok{host="beefy",db="seerr",engine="sqlite"} 1' "$T/rt.prom" && ok "database restore test metrics copied" || bad "database restore test metrics copied"

grep -q '^beefy_night_downloads_sab_paused_since_timestamp_seconds 1550' "$T/nd.prom" && grep -q 'beefy_night_downloads_updated_timestamp_seconds 1600' "$T/nd.prom" && ok "night downloads (SABnzbd pause) copied" || bad "night downloads (SABnzbd pause) copied"

FAKE_DOWN=1 "$S"
grep -q 1000 "$T/rt.prom" && ok "restore test metrics kept while beefy is down (weekly job, they only change while beefy runs)" || bad "restore test metrics kept while beefy is down"
grep -q 900 "$T/dr.prom" && ok "drift kept while beefy is down (it only changes while beefy runs)" || bad "drift kept while beefy is down"
grep -q 1100 "$T/ou.prom" && ok "OS update metrics kept while beefy is down" || bad "OS update metrics kept while beefy is down"
grep -q 1200 "$T/rl.prom" && ok "titles leaving soon kept while beefy is down" || bad "titles leaving soon kept while beefy is down"
grep -q 1300 "$T/tl.prom" && grep -q 1300 "$T/activity/beefy_transcode_limits.prom" && ok "transcode limits kept while beefy is down (monthly)" || bad "transcode limits kept while beefy is down"
[[ ! -e $T/hb.prom ]] && ok "job heartbeat removed while beefy is down (a kept copy would read as stale)" || bad "job heartbeat removed while beefy is down"
[[ ! -e $T/nd.prom ]] && ok "night downloads pause removed while beefy is down (a kept copy would alert forever)" || bad "night downloads pause removed while beefy is down"
[[ ! -e $T/idle.prom ]] && ok "idle metrics removed while beefy is down" || bad "idle metrics removed while beefy is down"
grep -q 'timestamp_seconds 100' "$T/wd.prom" && ok "watchdog digest kept while beefy is down" || bad "watchdog digest kept while beefy is down"

grep -q 'timestamp_seconds 200' "$T/st.prom" && grep -q 'timestamp_seconds 300' "$T/mv.prom" && ok "storage and mover kept while beefy is down" || bad "storage and mover kept while beefy is down"

grep -q 400 "$T/sm.prom" && grep -q 500 "$T/mm.prom" && grep -q 600 "$T/jp.prom" && ok "smart, media and popular kept while beefy is down" || bad "smart, media and popular kept while beefy is down"
grep -q 700 "$T/pb.prom" && ok "playback kept while beefy is down" || bad "playback kept while beefy is down"

echo 'garbage' > "$T/pb"
echo 'garbage' | tee "$T/sm" "$T/mm" "$T/jp" >/dev/null; echo 'garbage' > "$T/st"; echo 'garbage' > "$T/mv"; echo 'garbage' > "$T/wd"; "$S"
grep -q 'timestamp_seconds 200' "$T/st.prom" && grep -q 'timestamp_seconds 300' "$T/mv.prom" && ok "invalid storage and mover files do not replace the copies" || bad "invalid storage and mover files do not replace the copies"
grep -q 'timestamp_seconds 100' "$T/wd.prom" && ok "invalid watchdog file does not replace the copy" || bad "invalid watchdog file does not replace the copy"
grep -q 400 "$T/sm.prom" && grep -q 500 "$T/mm.prom" && grep -q 600 "$T/jp.prom" && ok "invalid smart, media and popular files do not replace the copies" || bad "invalid smart, media and popular files do not replace the copies"
grep -q 700 "$T/pb.prom" && ok "invalid playback file does not replace the copy" || bad "invalid playback file does not replace the copy"
echo 'garbage' > "$T/dr"; "$S"
grep -q 900 "$T/dr.prom" && ok "invalid drift file does not replace the copy" || bad "invalid drift file does not replace the copy"
echo 'garbage' > "$T/tl"; "$S"
grep -q 1300 "$T/tl.prom" && grep -q 1300 "$T/activity/beefy_transcode_limits.prom" && ok "invalid transcode limits file replaces neither copy" || bad "invalid transcode limits file replaces neither copy"
ls "$T" | grep -qE '(wd|st|mv|sm|mm|jp|pb|dr).prom\.' && bad "no temp file left" || ok "no temp file left"

# Only each file's own metric names, host="beefy" on families fastpi also writes; anything else rejects the whole file.
good() { printf '%s\n' 'smart_standby{host="beefy",disk="hdd-cold"} 1' 'smart_exporter_last_run_timestamp_seconds{host="beefy"} 400' > "$T/sm"
         printf '%s\n' 'beefy_requests{state="total"} 4' 'indexer_used{host="beefy",indexer="Some \"Name\"",kind="searches"} 3' 'beefy_media_metrics_updated_timestamp_seconds 500' > "$T/mm"
         printf '%s\n' 'beefy_mover_last_run_success 1' 'beefy_mover_last_run_timestamp_seconds 300' > "$T/mv"
         printf '%s\n' 'jellyfin_playback_watch_last_poll_timestamp_seconds 700' > "$T/pb"
         printf '%s\n' 'jf_popular_last_run_timestamp_seconds 600' > "$T/jp"
         printf '%s\n' 'systemd_job_last_result{host="beefy",scope="user",unit="retention.service"} 0' 'systemd_job_updated_timestamp_seconds{host="beefy"} 800' > "$T/hb"
         printf '%s\n' 'drift_items{host="beefy",kind="compose"} 4' 'drift_last_run_timestamp_seconds{host="beefy"} 900' > "$T/dr"
         printf '%s\n' 'db_restore_test_run_timestamp_seconds{host="beefy"} 1000' 'db_restore_test_ok{host="beefy",db="seerr",engine="sqlite"} 1' > "$T/rt"
         printf '%s\n' 'os_updates_run_ok{host="beefy"} 1' 'os_updates_last_run_timestamp_seconds{host="beefy"} 1100' > "$T/ou"
         printf '%s\n' 'beefy_retention_leaving_titles 0' 'beefy_retention_leaving_updated_timestamp_seconds 1200' > "$T/rl"
         printf '%s\n' 'beefy_transcode_limit_streams{part="hdr"} 2' 'beefy_transcode_limit_run_timestamp_seconds 1300' > "$T/tl"
         printf '%s\n' 'version_bump_result{host="beefy",project="A",kind="tag",name="a",from="1",to="2",age_days="4",result="applied",where=""} 1' 'version_bump_last_run_timestamp_seconds{host="beefy"} 1400' > "$T/vb"
         printf '%s\n' 'beefy_night_downloads_updated_timestamp_seconds 1600' > "$T/nd"
         printf '%s\n' 'docker_engine_update_result{host="beefy",result="current",from="1",to="1"} 1' 'docker_engine_update_last_run_timestamp_seconds{host="beefy"} 1500' > "$T/eu"
         printf '%s\n' 'beefy_idle_busy{reason="ssh"} 1' > "$T/id"; }
reject() {  # reject <fixture> <dest> <name> <lines...>
    local fx=$1 dst=$2 name=$3; shift 3
    good; "$S"; local before; before=$(cat "$dst")
    { cat "$fx"; printf '%s\n' "$@"; } > "$fx.new"; mv "$fx.new" "$fx"; "$S"
    [[ -e $dst && $(cat "$dst") == "$before" ]] && ok "$name" || bad "$name" "$(cat "$dst" 2>/dev/null)"
}
reject "$T/sm" "$T/sm.prom" "smart: host=fastpi series rejected" 'smart_healthy{host="fastpi",disk="sd"} 1'
reject "$T/sm" "$T/sm.prom" "smart: series without host rejected" 'smart_healthy{disk="sd"} 1'
reject "$T/sm" "$T/sm.prom" "smart: duplicate host label rejected" 'smart_healthy{host="beefy",host="fastpi"} 1'
reject "$T/sm" "$T/sm.prom" "smart: TYPE for a shared family rejected" '# TYPE smart_healthy counter'
reject "$T/sm" "$T/sm.prom" "smart: foreign family rejected" 'security_rootkit_warnings{host="beefy",tool="rkhunter"} 0'
reject "$T/mm" "$T/mm.prom" "media: indexer of fastpi rejected" 'indexer_used{host="fastpi",indexer="X",kind="searches"} 1'
reject "$T/mm" "$T/mm.prom" "media: fastpi backup family rejected" 'beefy_backup_snapshots 30'
reject "$T/pb" "$T/pb.prom" "playback: foreign family rejected" 'security_rootkit_warnings{host="fastpi",tool="rkhunter"} 0'
reject "$T/pb" "$T/pb.prom" "playback: host=fastpi rejected" 'jellyfin_playback_active{host="fastpi",method="x"} 1'
reject "$T/mv" "$T/mv.prom" "mover: security family rejected" 'security_rootkit_warnings{host="fastpi",tool="rkhunter"} 0'
reject "$T/mv" "$T/mv.prom" "mover: TYPE of a foreign family rejected" '# TYPE beefy_backup_snapshots gauge'
reject "$T/mv" "$T/mv.prom" "mover: host label other than beefy rejected" 'beefy_mover_moved_titles{host="fastpi"} 1'
reject "$T/nd" "$T/nd.prom" "night downloads: foreign family rejected" 'node_cpu_seconds_total 1'
reject "$T/hb" "$T/hb.prom" "heartbeat: host=fastpi rejected" 'systemd_job_last_result{host="fastpi",scope="user",unit="a.service"} 0'
reject "$T/hb" "$T/hb.prom" "heartbeat: series without host rejected" 'systemd_unit_failed{scope="user",unit="a.service"} 1'
reject "$T/hb" "$T/hb.prom" "heartbeat: foreign family rejected" 'node_cpu_seconds_total{host="beefy"} 1'
reject "$T/hb" "$T/hb.prom" "heartbeat: TYPE for a shared family rejected" '# TYPE systemd_job_last_result gauge'
reject "$T/dr" "$T/dr.prom" "drift: host=fastpi rejected" 'drift_items{host="fastpi",kind="unit"} 1'
reject "$T/dr" "$T/dr.prom" "drift: series without host rejected" 'drift_items{kind="unit"} 1'
reject "$T/dr" "$T/dr.prom" "drift: TYPE for a shared family rejected" '# TYPE drift_items gauge'
reject "$T/dr" "$T/dr.prom" "drift: foreign family rejected" 'node_cpu_seconds_total{host="beefy"} 1'
reject "$T/ou" "$T/ou.prom" "OS updates: host=fastpi rejected (fastpi writes the same family)" 'os_updates_run_ok{host="fastpi"} 0'
reject "$T/ou" "$T/ou.prom" "OS updates: series without host rejected" 'os_updates_run_ok 0'
reject "$T/ou" "$T/ou.prom" "OS updates: TYPE for the shared family rejected" '# TYPE os_updates_run_ok gauge'
reject "$T/ou" "$T/ou.prom" "OS updates: foreign family rejected" 'auto_update_result{host="beefy"} 1'
reject "$T/rl" "$T/rl.prom" "leaving soon: other retention family rejected" 'beefy_retention_bytes{state="keep"} 1'
reject "$T/rl" "$T/rl.prom" "leaving soon: host=fastpi rejected" 'beefy_retention_leaving_titles{host="fastpi"} 1'
reject "$T/tl" "$T/tl.prom" "transcode limits: foreign family rejected" 'beefy_mover_moved_titles 1'
reject "$T/tl" "$T/tl.prom" "transcode limits: host label other than beefy rejected" 'beefy_transcode_limit_streams{host="fastpi",part="4k"} 1'
reject "$T/vb" "$T/vb.prom" "version bump: host=fastpi rejected (fastpi writes the same family)" 'version_bump_result{host="fastpi",project="A",kind="tag",name="a",from="1",to="2",age_days="",result="applied",where=""} 1'
reject "$T/vb" "$T/vb.prom" "version bump: TYPE for the shared family rejected" '# TYPE version_bump_result gauge'
reject "$T/vb" "$T/vb.prom" "version bump: foreign family rejected" 'auto_update_result{host="beefy"} 1'
reject "$T/eu" "$T/eu.prom" "engine update: host=fastpi rejected" 'docker_engine_update_result{host="fastpi",result="updated",from="1",to="2"} 1'
reject "$T/eu" "$T/eu.prom" "engine update: foreign family rejected" 'os_updates_run_ok{host="beefy"} 1'
reject "$T/jp" "$T/jp.prom" "popular: malformed sample rejected" 'jf_popular_items{list="a"} 1 2 3'
reject "$T/jp" "$T/jp.prom" "popular: unterminated label rejected" 'jf_popular_items{list="a} 1'
reject "$T/rt" "$T/rt.prom" "restore test: host=fastpi rejected (fastpi writes the same family)" 'db_restore_test_ok{host="fastpi",db="authentik",engine="postgres"} 1'
reject "$T/rt" "$T/rt.prom" "restore test: series without host rejected" 'db_restore_test_ok{db="x",engine="sqlite"} 1'
reject "$T/rt" "$T/rt.prom" "restore test: TYPE for the shared family rejected" '# TYPE db_restore_test_ok gauge'
reject "$T/rt" "$T/rt.prom" "restore test: foreign family rejected" 'backup_restore_test_last_status{host="beefy"} 1'
good; "$S"; head -c 300000 /dev/zero | tr '\0' '#' >> "$T/jp"; cp "$T/jp.prom" "$T/jp.before"; "$S"
cmp -s "$T/jp.prom" "$T/jp.before" && ok "oversized file rejected" || bad "oversized file rejected"
good; printf '%s\n' 'security_rootkit_warnings{host="fastpi",tool="rkhunter"} 0' >> "$T/id"; "$S"
[[ ! -e $T/idle.prom ]] && ok "idle file with foreign series removed" || bad "idle file with foreign series removed"
good; "$S"; grep -qF 'indexer="Some \"Name\""' "$T/mm.prom" && grep -q beefy_idle_busy "$T/idle.prom" && ok "valid files (escaped label value) copied after rejections" || bad "valid files (escaped label value) copied after rejections"

echo 'beefy_watchdog_digest_updated_timestamp_seconds 100' > "$T/wd"; echo 'beefy_storage_updated_timestamp_seconds 200' > "$T/st"; good; "$S"
[[ $(cat "$T/rj.prom") == 'beefy_pull_files_rejected 0' ]] && ok "no rejection reported when every file is valid" || bad "no rejection reported when every file is valid" "$(cat "$T/rj.prom")"
echo 'beefy_new_family_total 0' >> "$T/st"; err=$("$S" 2>&1)
grep -qx 'beefy_pull_rejected{file="storage.prom"} 1' "$T/rj.prom" && grep -qx 'beefy_pull_files_rejected 1' "$T/rj.prom" && ok "rejected file reported as a metric" || bad "rejected file reported as a metric" "$(cat "$T/rj.prom")"
[[ $err == *storage.prom* && $err == *beefy_new_family_total* ]] && ok "log names the file and the metric" || bad "log names the file and the metric" "$err"
good; "$S"; echo 'node_x 1' >> "$T/id"; "$S" 2>/dev/null
grep -qx 'beefy_pull_rejected{file="beefy-idle.prom"} 1' "$T/rj.prom" && ok "rejected idle file reported" || bad "rejected idle file reported"
cp "$T/rj.prom" "$T/rj.before"; FAKE_DOWN=1 "$S"; cmp -s "$T/rj.prom" "$T/rj.before" && ok "report kept while beefy is down" || bad "report kept while beefy is down"

echo "$PASS passed, $FAIL failed"
[[ $FAIL == 0 ]]
