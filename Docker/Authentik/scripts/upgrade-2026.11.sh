#!/usr/bin/env bash
# Unattended Authentik upgrade 2026.8 -> 2026.11.1 with automatic rollback to 2026.8.7 (README "Upgrade to 2026.11").
set -uo pipefail

usage() {
  cat <<'EOF'
Usage: upgrade-2026.11.sh --dry-run    read-only steps only, prints the plan (no restart, no SSO write, no canary login)
       upgrade-2026.11.sh --run        the upgrade; starts only 02:00-02:50 (it must end before the 03:10 auto-update)
       upgrade-2026.11.sh --run --now  the upgrade at any time (attended)
       upgrade-2026.11.sh -h | --help
Steps: preflight, pre-check (canary login + MFA + forward-auth app, OIDC discovery, post-update check baseline, owner accounts),
backup (pg_dump, throwaway restore with counts, files tar), .env -> 2026.11.1, up server+worker, migrations applied (migration-state.py), 4 customization scripts,
post-update check, canary, OIDC, owner accounts. Any failure after the .env change: restore the dump, .env -> 2026.8.7, verify.
One Telegram line at the end through oob-alert.sh (direct, not through Traefik). Log: NIGHT_LOG (default below).
Next: tail -f /home/pi/.cache/claude-work/edge-cutover/night-log.md
EOF
}

# node (vpn-tiles check) comes from fnm, which a systemd unit's PATH lacks; same PATH as customization-check.service
export PATH=/home/pi/.local/share/fnm/aliases/default/bin:$PATH
D=/home/pi/Projects/Docker/Authentik
G=/home/pi/Projects/Docker/_global/scripts
LOG=${NIGHT_LOG:-/home/pi/.cache/claude-work/edge-cutover/night-log.md}
NEW=2026.11.1
BACK=2026.8.7
IMAGE=ghcr.io/goauthentik/server
APP_URL=https://specs.holy-grail.ch/
APP_TEXT="Holy Grail · Machines"
OIDC_SLUGS="ai-login dt-login"
CUSTOMIZE="flow-titles.py password-vault-hint.py password-policies.py unique-email.py"
STAMP=$(date +%F-%H%M)
DUMP=$D/backups/authentik-db-$STAMP-pre-$NEW.dump
FILES=$D/backups/authentik-files-$STAMP-pre-$NEW.tgz
RESTORE_TEST=authentik-upgrade-restore-test

MODE=""; NOW=0
for a in "$@"; do
  case "$a" in
    --dry-run) MODE=dry ;;
    --run) MODE=run ;;
    --now) NOW=1 ;;
    -h|--help) usage; exit 0 ;;
    --print-path) echo "$PATH"; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
done
[[ -n $MODE ]] || { usage >&2; exit 2; }

mkdir -p "$(dirname "$LOG")"
log() { local line; line="- $(date -Is) [$MODE] $*"; echo "$line"; echo "$line" >> "$LOG"; }
dc() { docker compose --project-directory "$D" -f "$D/docker-compose.yaml" "$@"; }
alert() { bash "$G/oob-alert.sh" "$1" >/dev/null 2>&1 && log "telegram sent" || log "telegram FAILED"; }
esc() { local s=${1//&/&amp;}; s=${s//</&lt;}; printf '%s' "${s//>/&gt;}"; }
tag() { sed -n 's/^AUTHENTIK_TAG=//p' "$D/.env"; }
counts() {
  local q='select (select count(*) from authentik_core_user), (select count(*) from authentik_core_group), (select count(*) from authentik_core_application), (select count(*) from authentik_flows_flow)'
  if [[ ${1:-live} == live ]]; then dc exec -T postgresql sh -c "psql -U \"\$POSTGRES_USER\" -d \"\$POSTGRES_DB\" -tA -c '$q'"
  else docker exec "$1" psql -U authentik -d authentik -tA -c "$q"; fi
}

exec 9>/home/pi/.cache/claude-work/edge-cutover/upgrade.lock
flock -n 9 || { log "another upgrade run holds the lock, stop"; exit 1; }

# --- read-only checks ---
wait_ready() { # wait_ready <max s>: SSO health through Traefik on the LAN, then both containers healthy
  local i c s
  for ((i = 0; i < $1; i += 2)); do
    c=$(curl -s -o /dev/null -m 3 --resolve sso.holy-grail.ch:443:192.168.1.2 -w '%{http_code}' https://sso.holy-grail.ch/-/health/ready/)
    [[ $c == 200 ]] && break; sleep 2
  done
  [[ $c == 200 ]] || { log "sso not ready after $1 s (last $c)"; return 1; }
  for i in $(seq 1 60); do
    s=$(docker inspect authentik-server authentik-worker --format '{{.Name}}={{.State.Health.Status}}' | tr '\n' ' ')
    case "$s" in *starting*|*unhealthy*) sleep 5 ;; *) break ;; esac
  done
  log "sso health 200, containers: $s"
  [[ $s == *"authentik-server=healthy"*"authentik-worker=healthy"* ]]
}

oidc() {
  local slug out ok=0
  for slug in $OIDC_SLUGS; do
    out=$(curl -s -m 15 "https://sso.holy-grail.ch/application/o/$slug/.well-known/openid-configuration" | python3 -c '
import json, sys, urllib.request
d = json.load(sys.stdin)
keys = len(json.load(urllib.request.urlopen(d["jwks_uri"], timeout=15))["keys"])
print("issuer=%s jwks=%d" % (bool(d.get("issuer")), keys))' 2>/dev/null)
    log "oidc $slug: ${out:-ERR}"
    [[ $out == "issuer=True jwks="[1-9]* ]] || ok=1
  done
  return $ok
}

owners() { # prints "<user> pw=<n> totp=<n>" for the owner's two accounts (names from provision-admin-account.py); counts only
  local users
  users=$(sed -n 's/^\(EVERYDAY\|ADMIN\) = "\(.*\)"$/\2/p' "$D/scripts/provision-admin-account.py" | xargs)
  { echo "USERS = '$users'.split()"; cat <<'PY'; } | docker exec -i authentik-server ak shell 2>/dev/null | sed -n 's/^@//p'
from authentik.core.models import User
from authentik.stages.authenticator_totp.models import TOTPDevice
try:
    from authentik.stages.password.models import PasswordDevice
except ImportError:
    PasswordDevice = None
for u in User.objects.filter(username__in=USERS).order_by("username"):
    pw = PasswordDevice.objects.filter(user=u).count() if PasswordDevice else int(u.has_usable_password())
    print(f"@{u.username} active={u.is_active} pw={pw} totp={TOTPDevice.objects.filter(user=u, confirmed=True).count()}")
PY
}

owners_ok() {
  local out; out=$(owners); log "owner accounts: $(tr '\n' ';' <<<"$out")"
  [[ $(grep -c 'active=True pw=1 totp=[1-9]' <<<"$out") == 2 ]]
}

postcheck() { # postcheck <label>: sets PC_FAILED (ids) and PC_LINE
  local out; out=$(bash "$G/post-update-check.sh" Authentik 2>&1)
  PC_LINE=$(grep '^post-update:' <<<"$out" | tail -1)
  PC_FAILED=$(sed -n 's/^FAILED: //p' <<<"$out")
  log "post-update check $1: ${PC_LINE:-no summary} ${PC_FAILED:+FAILED: $PC_FAILED}"
  [[ -n $PC_LINE ]]
}

no_new_fails() { local id; for id in $PC_FAILED; do [[ " $BASE_FAILED " == *" $id "* ]] || return 1; done; }

canary() {
  local out rc; out=$(bash "$D/scripts/canary-verify.sh" "$APP_URL" "$APP_TEXT" 2>&1); rc=$?
  log "canary-verify: $(grep -E '^(SSO_VERIFY|APP_|LOGIN_)' <<<"$out" | cut -c1-120 | tr '\n' ';') rc=$rc"
  return $rc
}

customize() { # customize apply|dry: runs the 4 scripts; dry fails when any would still change something
  local s out bad=0
  for s in $CUSTOMIZE; do
    if [[ $1 == dry ]]; then out=$(docker exec -i -e DRY_RUN=1 authentik-server ak shell < "$D/scripts/$s" 2>&1)
    else out=$(docker exec -i authentik-server ak shell < "$D/scripts/$s" 2>&1); fi
    log "$1 $s: $(grep -E '^(CHANGE|WOULD|WARN|FAIL)|Traceback|Error' <<<"$out" | cut -c1-140 | tr '\n' ';' | sed 's/;$//')"
    grep -qE '^FAIL|Traceback' <<<"$out" && bad=1
    [[ $1 == dry ]] && grep -q '^WOULD' <<<"$out" && bad=1
  done
  return $bad
}

backup() { # backup <dump>: pg_dump, size + list, throwaway restore with equal counts, files tar
  local dump=$1 size entries live restored rc
  ( umask 077; dc exec -T postgresql sh -c 'pg_dump -U "$POSTGRES_USER" -Fc "$POSTGRES_DB"' > "$dump" ) || { log "pg_dump FAILED"; return 1; }
  size=$(stat -c %s "$dump")
  [[ $size -gt 1000000 ]] || { log "dump too small: $size bytes"; return 1; }
  entries=$(docker run --rm -i --network none --entrypoint pg_restore postgres:18.7-alpine --list < "$dump" | grep -vc '^;')
  docker rm -f "$RESTORE_TEST" >/dev/null 2>&1
  docker run -d --name "$RESTORE_TEST" --network none -e POSTGRES_PASSWORD=throwaway -e POSTGRES_USER=authentik -e POSTGRES_DB=authentik postgres:18.7-alpine >/dev/null
  for i in $(seq 1 60); do docker exec "$RESTORE_TEST" pg_isready -U authentik -d authentik >/dev/null 2>&1 && break; sleep 1; done
  sleep 3
  docker exec -i "$RESTORE_TEST" pg_restore -U authentik -d authentik --no-owner --exit-on-error < "$dump"; rc=$?
  restored=$(counts "$RESTORE_TEST"); live=$(counts live)
  docker rm -f "$RESTORE_TEST" >/dev/null
  log "backup: $dump dump size $((size / 1024)) KB on disk, $entries entries; throwaway restore rc=$rc users|groups|apps|flows $restored, live $live"
  [[ $rc == 0 && -n $live && $restored == "$live" ]] || { log "restore test FAILED"; return 1; }
  [[ $MODE == dry ]] && return 0
  sudo tar czf "$FILES" -C "$D" data certs blueprints custom-templates .env || { log "files tar FAILED"; return 1; }
  sudo chown pi:pi "$FILES"; chmod 600 "$FILES"
  log "files tar $FILES $(( $(stat -c %s "$FILES") / 1024 )) KB on disk"
}

set_tag() {
  sed -i "s/^AUTHENTIK_TAG=.*/AUTHENTIK_TAG=$1/" "$D/.env"
  [[ $(tag) == "$1" ]] || { log ".env edit to $1 FAILED"; return 1; }
  log ".env AUTHENTIK_TAG=$1"
}

finish() { bash "$G/maintenance-silence.sh" off >/dev/null 2>&1; log "maintenance silence off"; }

rollback() { # rollback <reason>
  local reason=$1 rc
  log "ROLLBACK start: $reason"
  dc stop server worker 2>&1 | tail -1
  if dc exec -T postgresql sh -c 'dropdb -U "$POSTGRES_USER" --force "$POSTGRES_DB" && createdb -U "$POSTGRES_USER" -O "$POSTGRES_USER" -E UTF8 "$POSTGRES_DB"' \
     && dc exec -T postgresql sh -c 'pg_restore -U "$POSTGRES_USER" -d "$POSTGRES_DB" --no-owner --exit-on-error' < "$DUMP"; then
    log "rollback restore ok, live users|groups|apps|flows $(counts live)"
    set_tag "$BACK" && dc up -d server worker 2>&1 | tail -1
    if wait_ready 600 && canary && postcheck rollback && no_new_fails && owners_ok; then
      log "ROLLBACK OK: $BACK running, verified"
      alert "🟠 <b>Authentik upgrade rolled back</b>

• $(esc "$reason")
• now $BACK, login + MFA verified, post-update $(esc "$PC_LINE")"
      finish; exit 1
    fi
    rc="verify after rollback failed"
  else
    rc="DB restore failed"
  fi
  log "ROLLBACK FAILED: $rc"
  alert "🔴 <b>Authentik rollback FAILED, SSO may be down</b>

• upgrade failed: $(esc "$reason")
• rollback: $(esc "$rc")
• fastpi, Docker/Authentik: dump $(esc "$DUMP"), log $(esc "$LOG")"
  finish; exit 3
}

# --- run ---
log "start: live tag $(tag), target $NEW, rollback $BACK"
cur=$(tag)
[[ $cur == 2026.8.* ]] || { log "live tag $cur is not 2026.8.x, stop"; exit 1; }
for t in "$NEW" "$BACK"; do
  docker image inspect "$IMAGE:$t" >/dev/null 2>&1 || { log "image $IMAGE:$t not pulled, stop"; [[ $MODE == run ]] && alert "🟠 <b>Authentik upgrade not started</b>

• image $t missing"; exit 1; }
done
avail=$(awk '/MemAvailable/ {print int($2/1024)}' /proc/meminfo); free=$(df -BG --output=avail "$D" | tail -1 | tr -dc 0-9)
log "preflight: images $NEW + $BACK present, RAM available ${avail} MB, disk free ${free} GB"
(( avail >= 700 && free >= 5 )) || { log "below the resource floor (700 MB RAM, 5 GB disk), stop"; [[ $MODE == run ]] && alert "🟠 <b>Authentik upgrade not started</b>

• below the resource floor"; exit 1; }
bash "$G/oob-alert.sh" --check >/dev/null 2>&1 && log "alert path ok" || { log "alert path FAILED, stop"; exit 1; }
hm=$((10#$(date +%H%M)))
if [[ $MODE == run && $NOW == 0 ]] && (( hm < 200 || hm > 250 )); then
  log "outside 02:00-02:50: it could not finish before the 03:10 auto-update, not started"
  alert "🟠 <b>Authentik upgrade not started</b>

• started outside 02:00-02:50, still $cur"; exit 1
fi

if [[ $MODE == dry ]]; then
  log "pre-check: canary login skipped in the dry run (it switches the canary account on and off)"
else
  canary || { log "pre-check canary FAILED, nothing changed, stop"; alert "🟠 <b>Authentik upgrade not started</b>

• canary login failed before the upgrade, still $cur"; exit 1; }
fi
oidc || { log "pre-check OIDC discovery failed, stop"; [[ $MODE == run ]] && alert "🟠 <b>Authentik upgrade not started</b>

• OIDC discovery failed before the upgrade, still $cur"; exit 1; }
postcheck baseline || { log "post-update check gave no summary, stop"; [[ $MODE == run ]] && alert "🟠 <b>Authentik upgrade not started</b>

• post-update check broken"; exit 1; }
BASE_FAILED=$PC_FAILED
owners_ok || { log "owner accounts not as expected, stop"; [[ $MODE == run ]] && alert "🟠 <b>Authentik upgrade not started</b>

• owner accounts check failed"; exit 1; }
ms=$(python3 "$D/scripts/migration-state.py" authentik-worker); log "migrations on $cur (ak migrate --check): $ms"
[[ $ms == applied ]] || { log "migration check does not say applied before the upgrade, stop"; [[ $MODE == run ]] && alert "🟠 <b>Authentik upgrade not started</b>

• migration check broken: $(esc "$ms")"; exit 1; }
customize dry && log "customizations: nothing to change on $cur" || log "customizations: dry run lists changes on $cur (see lines above)"

if [[ $MODE == dry ]]; then
  backup /home/pi/.cache/claude-work/edge-cutover/dryrun-authentik.dump; rc=$?
  rm -f /home/pi/.cache/claude-work/edge-cutover/dryrun-authentik.dump
  (( rc == 0 )) || exit 1
  cat <<EOF
PLAN (--run): maintenance silence on 1h; backup $DUMP + files tar; .env $cur -> $NEW; up -d server worker; wait ready, then up to 5 min for "ak migrate --check" = applied;
  apply $CUSTOMIZE; wait 180 s for the worker's blueprints, dry run again (re-apply once if reset); post-update check no new FAILED vs baseline (${BASE_FAILED:-none});
  canary login + MFA + $APP_URL; OIDC $OIDC_SLUGS; owners pw=1 totp>=1; Telegram result.
  Any failure after the .env change: stop server worker, restore $DUMP, .env -> $BACK, up, verify; Telegram; rollback failure -> 🔴 Telegram.
EOF
  log "dry run done"; exit 0
fi

bash "$G/maintenance-silence.sh" on 1 "authentik $NEW upgrade" >/dev/null 2>&1 && log "maintenance silence on 1h"
backup "$DUMP" || { log "backup FAILED, nothing changed, stop"; alert "🟠 <b>Authentik upgrade not started</b>

• backup or restore test failed, still $cur"; finish; exit 1; }
cp -p "$D/.env" "$D/backups/env-before-$NEW-$STAMP.env"
set_tag "$NEW" || rollback ".env edit failed"
t0=$(date -Is)
dc up -d server worker 2>&1 | tail -2
wait_ready 900 || rollback "$NEW did not become ready"
for i in $(seq 1 30); do
  ms=$(python3 "$D/scripts/migration-state.py" authentik-worker); mrc=$?
  [[ $mrc == 0 ]] && break; sleep 10
done
log "migrations (ak migrate --check): $ms; errors since start: $(docker logs --since "$t0" authentik-server 2>&1 | grep -ciE '"level": ?"(error|critical)"')"
[[ $mrc == 0 ]] || rollback "migrations not applied: $ms"

customize apply || rollback "a customization script failed"
sleep 180
if ! customize dry; then
  log "customizations reset again after the worker start, re-applying once"
  customize apply || rollback "a customization script failed (second pass)"
  sleep 60
  customize dry || rollback "customizations keep getting reset"
fi
postcheck after || rollback "post-update check gave no summary"
no_new_fails || rollback "post-update check: new failures $PC_FAILED (baseline ${BASE_FAILED:-none})"
canary || rollback "canary login, MFA or forward-auth app failed on $NEW"
oidc || rollback "OIDC discovery failed on $NEW"
owners_ok || rollback "owner accounts lost their password device or TOTP"

log "UPGRADE OK: $NEW running and verified"
alert "✅ <b>Authentik $NEW upgrade done</b>

• login + MFA, forward auth, OIDC ok; post-update $(esc "$PC_LINE")"
finish
echo "Next: tail -30 $LOG"
