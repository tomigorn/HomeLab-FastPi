#!/usr/bin/env bash
# Runs post-update-check.sh against fake check files, and update-project.sh against a fake docker. Usage: scripts/test_post_update_check.sh
HERE=$(cd "$(dirname "$0")" && pwd)
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }
S="$HERE/post-update-check.sh"
mkdir -p "$T/checks"
cat > "$T/checks/Good.sh" <<'EOF'
check good.one '^yes$' "$(echo yes)"
if want web; then check good.web '^200$' "$(echo 200)"; fi
EOF
cat > "$T/checks/Bad.sh" <<'EOF'
check bad.fine '^ok$' "$(echo ok)"
check bad.gone '^present$' "$(echo missing)"
if want db; then check bad.db '^up$' "$(echo down)"; fi
if want web; then check bad.web '^x$' "$(echo x)"; fi
EOF
export POST_UPDATE_DIR="$T/checks"

out=$("$S" Good 2>&1); rc=$?
[[ $rc == 0 ]] && ok "all checks pass -> exit 0" || bad "all checks pass -> exit 0" "rc=$rc $out"
[[ $out == *"PASS good.one"* && $out == *"PASS good.web"* ]] && ok "lists each passing check" || bad "lists each passing check" "$out"

out=$("$S" Bad 2>&1); rc=$?
[[ $rc == 1 ]] && ok "a missing customization -> exit 1" || bad "a missing customization -> exit 1" "rc=$rc"
[[ $out == *"FAIL bad.gone"*"got: missing"* ]] && ok "names the failed check and what it got" || bad "names the failed check and what it got" "$out"
[[ $(tail -1 <<<"$out") == "FAILED: bad.gone bad.db" ]] && ok "last line lists the failed ids" || bad "last line lists the failed ids" "$(tail -1 <<<"$out")"

out=$(SERVICES="web" "$S" Bad 2>&1); rc=$?
[[ $rc == 1 && $out != *bad.db* && $out == *"PASS bad.web"* && $out == *"FAIL bad.gone"* ]] && ok "SERVICES limits want-blocks, unscoped checks still run" || bad "SERVICES limits want-blocks" "rc=$rc $out"

out=$("$S" good 2>&1); rc=$?
[[ $rc == 0 && $out == *good.one* ]] && ok "project name is case-insensitive" || bad "project name is case-insensitive" "rc=$rc $out"

out=$("$S" Nope 2>&1); rc=$?
[[ $rc == 2 ]] && ok "unknown project -> exit 2" || bad "unknown project -> exit 2" "rc=$rc $out"

out=$("$S" all 2>&1); rc=$?
[[ $rc == 1 && $out == *"== Good"* && $out == *"== Bad"* ]] && ok "all runs every project, fails if one fails" || bad "all runs every project" "rc=$rc $out"

out=$("$S" --list 2>&1)
[[ $out == *"Bad"*"Good"* ]] && ok "--list names the projects" || bad "--list names the projects" "$out"

cat > "$T/checks/Long.sh" <<'EOF'
check long.out '^short$' "$(printf 'x%.0s' {1..300})"
EOF
out=$("$S" Long 2>&1)
(( $(grep 'FAIL long.out' <<<"$out" | wc -c) < 140 )) && ok "a failing value is cut short" || bad "a failing value is cut short" "$out"

# Container policy (policy_check.py): a gate for one project (violation fails the check), skipped for all.
printf '#!/bin/sh\necho "Good/app: cap_drop"; echo "policy: 1 violations, 0 excepted, 0 stale exceptions"; exit 1\n' > "$T/policy"
printf '#!/bin/sh\necho "policy: unknown project" >&2; exit 2\n' > "$T/policy-unknown"
chmod +x "$T/policy" "$T/policy-unknown"
out=$(POLICY_CHECK="$T/policy" "$S" Good 2>&1); rc=$?
[[ $rc == 1 && $out == *"== policy"*"Good/app: cap_drop"* && $out == *"FAILED: "*policy* ]] && ok "policy violations fail the check" || bad "policy violations fail the check" "rc=$rc $out"
printf '#!/bin/sh\necho "policy: 0 violations, 2 excepted, 0 stale exceptions"; exit 0\n' > "$T/policy-clean"; chmod +x "$T/policy-clean"
out=$(POLICY_CHECK="$T/policy-clean" "$S" Good 2>&1); rc=$?
[[ $rc == 0 && $out == *"== policy"* ]] && ok "clean policy passes" || bad "clean policy passes" "rc=$rc $out"
out=$(POLICY_CHECK="$T/policy-unknown" "$S" Good 2>&1)
[[ $out != *"== policy"* ]] && ok "no compose project -> no policy section" || bad "no compose project -> no policy section" "$out"
out=$(POLICY_CHECK="$T/policy" "$S" all 2>&1)
[[ $out != *"== policy"* ]] && ok "all skips the policy report" || bad "all skips the policy report" "$out"

# update-project.sh: a failing customization check rolls back; a passing one keeps the update.
mkdir -p "$T/bin" "$T/Demo"
cat > "$T/bin/docker" <<'STUB'
#!/usr/bin/env bash
echo "$*" >> "$FAKE_LOG"
case "$*" in
  info) exit 0 ;;
  "compose config --format json") echo '{"name":"demo","services":{"app":{"image":"img:1"}}}' ;;
  "compose ps -q") echo cid1 ;;
  "inspect -f {{.Name}} {{.Config.Image}} {{.Id}} {{.RestartCount}} "*" cid1") echo "/demo-app img:1 cid1 0 app" ;;
  "inspect -f {{.Image}} demo-app") echo sha:old ;;
  "tag "*" rollback.invalid/"*|"tag "*:rollback-*) : ;;
  "tag "*) touch "$FAKE_DIR/rolled" ;;
  "image ls "*|"image rm "*) : ;;
  inspect\ -f\ \{\{.State.Status\}\}\|*) [[ -e $FAKE_DIR/rolled ]] && echo "running|nohc|sha:old|cid3|0" || echo "running|nohc|sha:new|cid2|0" ;;
  *"com.docker.compose.service"*) echo app ;;
  "inspect -f {{.State.Status}} {{.Image}} demo-app") echo "running sha:old" ;;
  compose*) : ;;
  *) echo "unexpected: $*" >&2; exit 9 ;;
esac
STUB
chmod +x "$T/bin/docker"
export FAKE_LOG="$T/log" FAKE_DIR="$T" WAIT=0 ROLLBACK_WAIT=0 CHECK_TRIES=1 HOME="$T"
U="$HERE/update-project.sh"

echo 'check demo.ok "^ok$" "$(echo ok)"' > "$T/checks/Demo.sh"
out=$(PATH="$T/bin:$PATH" "$U" "$T/Demo" pull 2>&1); rc=$?
[[ $rc == 0 && $out == *"custom: OK"* ]] && ok "update-project runs the project's customization check" || bad "update-project runs the customization check" "rc=$rc $out"

echo 'check demo.lost "^here$" "$([[ -e $FAKE_DIR/rolled ]] && echo here || echo gone)"' > "$T/checks/Demo.sh"
rm -f "$T/rolled"; out=$(PATH="$T/bin:$PATH" "$U" "$T/Demo" pull 2>&1); rc=$?
[[ $rc == 1 && $out == *"custom: FAIL demo.lost"* && $out == *"ROLLED BACK demo"* ]] && ok "a dropped customization rolls the update back" || bad "a dropped customization rolls back" "rc=$rc $out"

echo 'check demo.lost "^here$" "$(echo gone)"' > "$T/checks/Demo.sh"
rm -f "$T/rolled"; out=$(PATH="$T/bin:$PATH" "$U" "$T/Demo" pull 2>&1); rc=$?
[[ $rc == 3 && $out == *"rollback: customizations still missing"* ]] && ok "still missing after the rollback -> exit 3" || bad "still missing after the rollback -> exit 3" "rc=$rc $out"
echo 'check demo.lost "^here$" "$([[ -e $FAKE_DIR/rolled ]] && echo here || echo gone)"' > "$T/checks/Demo.sh"

rm -f "$T/rolled"; out=$(POST_CHECK=0 PATH="$T/bin:$PATH" "$U" "$T/Demo" pull 2>&1); rc=$?
[[ $rc == 0 && $out != *custom:* ]] && ok "POST_CHECK=0 skips it" || bad "POST_CHECK=0 skips it" "rc=$rc $out"

rm -f "$T/rolled"; out=$(CHECK='true' PATH="$T/bin:$PATH" "$U" "$T/Demo" pull 2>&1); rc=$?
[[ $rc == 1 && $out == *"check : OK (true)"* && $out == *"custom: FAIL"* ]] && ok "an explicit CHECK runs as well" || bad "an explicit CHECK runs as well" "rc=$rc $out"

rm -f "$T/checks/Demo.sh" "$T/rolled"; out=$(PATH="$T/bin:$PATH" "$U" "$T/Demo" pull 2>&1); rc=$?
[[ $rc == 0 && $out != *custom:* ]] && ok "no check file -> container checks only" || bad "no check file -> container checks only" "rc=$rc $out"

# The repo's registry and its checks name the same ids (Docker/CUSTOMIZATIONS.md "Verify" column vs post-update.d).
REPO_D=$(cd "$HERE/.." && pwd)/post-update.d; REG=$(cd "$HERE/../.." && pwd)/CUSTOMIZATIONS.md
if [[ -d $REPO_D && -f $REG ]]; then
  diffs=$(python3 - "$REPO_D" "$REG" <<'PY'
import pathlib, re, sys
d, reg = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]).read_text()
checks = {m for f in [*d.glob("*.sh"), *d.glob("paused/*.sh")] for m in re.findall(r"^\s*check ([a-z0-9][a-z0-9.-]*) ", f.read_text(), re.M)}
listed, col, width, ragged = set(), None, 0, []
for n, line in enumerate(reg.splitlines(), 1):
    cells = [c.strip() for c in re.split(r"(?<!\\)\|", line.strip().strip("|"))] if line.startswith("|") else None
    if not cells:
        col = None
    elif any(c.startswith("Verify") for c in cells):
        col, width = next(i for i, c in enumerate(cells) if c.startswith("Verify")), len(cells)
    elif col is not None and not set("".join(cells)) <= set("-: "):
        if len(cells) != width:
            ragged.append(f"line{n}:{len(cells)}/{width}")
        if len(cells) > col:
            listed |= set(re.findall(r"`([a-z0-9][a-z0-9-]*\.[a-z0-9.-]+)`", cells[col]))
print(" ".join(sorted(f"+{x}" for x in checks - listed) + sorted(f"-{x}" for x in listed - checks) + [f"ragged:{r}" for r in ragged]))
PY
)
  [[ -z $diffs ]] && ok "registry and checks name the same ids" || bad "registry and checks name the same ids" "(+ check without registry row, - row without check, ragged: a row whose cell count differs from the header, e.g. an unescaped |): $diffs"
  dup=$(grep -hoE '^\s*check [a-z0-9.-]+ ' "$REPO_D"/*.sh "$REPO_D"/paused/*.sh | awk '{print $2}' | sort | uniq -d | xargs)
  [[ -z $dup ]] && ok "check ids are unique" || bad "check ids are unique" "$dup"
  for f in "$REPO_D"/*.sh "$REPO_D"/paused/*.sh; do bash -n "$f" || bad "syntax $(basename "$f")"; done
  # auto-update.service runs with NoNewPrivileges: sudo in a check fails and rolls back a good update.
  sudo_auto=$(for p in $(awk '$1 == "auto" || $1 == "edge-auto" {print $2}' "$HERE/../auto-update.conf"); do grep -lw sudo "$REPO_D/$p.sh" 2>/dev/null; done | xargs -r -n1 basename | xargs)
  [[ -z $sudo_auto ]] && ok "checks of auto-applied projects need no sudo" || bad "checks of auto-applied projects need no sudo" "$sudo_auto"
fi

# Checks whose answer depends on a sleeping host, run from the real check files against a fake curl.
mkdir -p "$T/fake"
cat > "$T/fake/curl" <<'EOF'
#!/bin/sh
case "$*" in
  *api/v3/json*) printf '%s' "$FAKE_CUP" ;;
  *api/v1/query*) printf '%s' "$FAKE_PROBE" ;;
  *api/v2/alerts*) printf '%s' "$FAKE_ALERTS" ;;
  *:9002/nc*) printf '%s' "$FAKE_NC" ;;
  *) echo 000 ;;
esac
EOF
for c in sleep docker sudo; do printf '#!/bin/sh\nexit 1\n' > "$T/fake/$c"; done
chmod +x "$T/fake/"*
real() { PATH="$T/fake:$PATH" POST_UPDATE_DIR="$HERE/../post-update.d" "$S" "$1" </dev/null 2>&1 | grep -E "^  (PASS|FAIL) $2 "; }
both='{"last_updated":"2026-11-07T03:07:47Z","images":[{"server":"beefy"},{"server":"fastpi"}]}'
one='{"last_updated":"2026-11-07T03:07:47Z","images":[{"server":"fastpi"}]}'
probe() { printf '{"data":{"result":[{"value":[1,"%s"]}]}}' "$1"; }
FAKE_ALERTS='[]'; export FAKE_ALERTS
export FAKE_CUP=$both FAKE_PROBE=$(probe 1)
[[ $(real Cup cup.api-servers) == *PASS* ]] && ok "cup: both servers listed" || bad "cup: both servers listed" "$(real Cup cup.api-servers)"
export FAKE_CUP=$one FAKE_PROBE=$(probe 0)
[[ $(real Cup cup.api-servers) == *PASS*"beefy off at last refresh"* ]] && ok "cup: beefy asleep at the last refresh is no failure" || bad "cup: beefy asleep at the last refresh is no failure" "$(real Cup cup.api-servers)"
export FAKE_CUP=$one FAKE_PROBE=$(probe 1)
[[ $(real Cup cup.api-servers) == *FAIL* ]] && ok "cup: beefy awake at the last refresh but missing fails" || bad "cup: beefy awake at the last refresh but missing fails" "$(real Cup cup.api-servers)"
export FAKE_CUP=$one FAKE_PROBE='{"data":{"result":[]}}'
[[ $(real Cup cup.api-servers) == *FAIL* ]] && ok "cup: unknown beefy state fails" || bad "cup: unknown beefy state fails" "$(real Cup cup.api-servers)"
export FAKE_CUP='{"last_updated":"2026-11-07T03:07:47Z","images":[{"server":"beefy"}]}' FAKE_PROBE=$(probe 0)
[[ $(real Cup cup.api-servers) == *FAIL* ]] && ok "cup: fastpi missing fails" || bad "cup: fastpi missing fails" "$(real Cup cup.api-servers)"
stale() { printf '[{"labels":{"alertname":"SecurityScanStale","subject":"%s"}}]' "$1"; }
FAKE_ALERTS=$(stale images-tower)
[[ $(real Host host.security-scan-fresh) == *PASS* ]] && ok "stale tower scan (tower sleeps) is no failure" || bad "stale tower scan (tower sleeps) is no failure" "$(real Host host.security-scan-fresh)"
FAKE_ALERTS=$(stale images-beefy)
[[ $(real Host host.security-scan-fresh) == *FAIL* ]] && ok "stale beefy scan fails" || bad "stale beefy scan fails" "$(real Host host.security-scan-fresh)"
FAKE_ALERTS='[{"labels":{"alertname":"ContainerExporterStale"}}]'
[[ $(real Host host.security-scan-fresh) == *FAIL* ]] && ok "stale alert without subject fails" || bad "stale alert without subject fails" "$(real Host host.security-scan-fresh)"

tw_ver=$(cat "$HERE/../../Tower-Waker/app/VERSION")
export FAKE_NC="<footer>v$tw_ver</footer>"
[[ $(real Tower-Waker tower-waker.version) == *PASS* ]] && ok "tower-waker: footer v<VERSION> matches" || bad "tower-waker: footer v<VERSION> matches" "$(real Tower-Waker tower-waker.version)"
export FAKE_NC="<footer>tower-waker $tw_ver</footer>"
[[ $(real Tower-Waker tower-waker.version) == *FAIL* ]] && ok "tower-waker: old footer (old code, new VERSION mounted) fails" || bad "tower-waker: old footer (old code, new VERSION mounted) fails" "$(real Tower-Waker tower-waker.version)"
export FAKE_NC="<footer>v0.0.1</footer>"
[[ $(real Tower-Waker tower-waker.version) == *FAIL* ]] && ok "tower-waker: other version fails" || bad "tower-waker: other version fails" "$(real Tower-Waker tower-waker.version)"

# Version pins compare the running image with the one its compose file names, so a deliberate bump passes and a lost pin fails.
mkdir -p "$T/fake2"; cp "$T/fake/curl" "$T/fake/sudo" "$T/fake/sleep" "$T/fake2/"
cat > "$T/fake2/docker" <<'EOF2'
#!/bin/sh
case "$*" in
  "inspect -f {{index .Config.Labels"*) echo "/w /w/docker-compose.yaml $FAKE_SVC" ;;
  "inspect -f {{.Config.Image}} "*) echo "$FAKE_RUN" ;;
  compose*config*) printf '{"services":{"%s":{"image":"%s"}}}' "$FAKE_SVC" "$FAKE_WANT" ;;
  *) exit 1 ;;
esac
EOF2
chmod +x "$T/fake2/docker"
pin() { PATH="$T/fake2:$PATH" POST_UPDATE_DIR="$HERE/../post-update.d" "$S" "$1" </dev/null 2>&1 | grep -E "^  (PASS|FAIL) $2 "; }
export FAKE_SVC=traefik FAKE_RUN=traefik:v3.9.1 FAKE_WANT=traefik:v3.9.1
[[ $(pin Traefik traefik.version-pin) == *PASS* ]] && ok "pin: bumped tag in compose and running passes" || bad "pin: bumped tag in compose and running passes" "$(pin Traefik traefik.version-pin)"
export FAKE_RUN=traefik:v3.8.0
[[ $(pin Traefik traefik.version-pin) == *FAIL* ]] && ok "pin: running differs from compose fails" || bad "pin: running differs from compose fails" "$(pin Traefik traefik.version-pin)"
export FAKE_RUN=traefik:latest FAKE_WANT=traefik:latest
[[ $(pin Traefik traefik.version-pin) == *FAIL* ]] && ok "pin: unpinned tag fails" || bad "pin: unpinned tag fails" "$(pin Traefik traefik.version-pin)"

# The collector (customization-check.service) runs as a system service: no user bus env, home read-only.
mkdir -p "$T/fake3" "$T/home/.config/systemd/user"
printf '#!/bin/sh\n[ -n "$XDG_RUNTIME_DIR" ] || { echo "no user bus" >&2; exit 1; }\necho enabled\n' > "$T/fake3/systemctl"
chmod +x "$T/fake3/systemctl"
cp "$HERE/../../Tower-Waker/scripts/tower-maintenance."{service,timer} "$T/home/.config/systemd/user/"
tw=$(env -u XDG_RUNTIME_DIR HOME="$T/home" PATH="$T/fake3:$T/fake:$PATH" POST_UPDATE_DIR="$HERE/../post-update.d" "$S" Tower-Waker </dev/null 2>&1 | grep -E "^  (PASS|FAIL) tower-waker.maintenance ")
[[ $tw == *PASS* ]] && ok "tower-waker.maintenance: passes without XDG_RUNTIME_DIR (collector service)" || bad "tower-waker.maintenance: passes without XDG_RUNTIME_DIR (collector service)" "$tw"

if [[ -r /home/pi/Projects/Docker/Traefik/traefik/secrets/crowdsec_lapi_key ]]; then
  mkdir -p "$T/fake4"
  cat > "$T/fake4/docker" <<'EOF4'
#!/bin/bash
[[ $1 == exec ]] && exit 0
for a; do [[ $a == -v ]] && { printf 999; exit 0; }; done
grep -q '^X-Crowdsec-Appsec-Api-Key: .' || { printf 401; exit 0; }
[[ $* == *"Uri: /.env"* ]] && printf 403 || printf 200
EOF4
  printf '#!/bin/sh\necho "mktemp: Read-only file system" >&2\nexit 1\n' > "$T/fake4/mktemp"
  chmod +x "$T/fake4/"*
  as=$(PATH="$T/fake4:$PATH" bash "$HERE/../../CrowdSec/tests/test_appsec.sh" </dev/null 2>&1 | tail -1)
  [[ $as == "0 failed" ]] && ok "test_appsec.sh: key header via stdin, no temp file (read-only home)" || bad "test_appsec.sh: key header via stdin, no temp file (read-only home)" "$as"
fi

# FB-39: a broken check file must not stop `all`: an unset variable fails its own check, an unparsable file fails as <Project>.file, the next project still runs.
mkdir -p "$T/broken"
printf 'check aaa.first %s "$(echo %s)"\ncheck aaa.unset %s "$UNSET_IN_TEST"\n' "'^ok$'" ok "'^x$'" > "$T/broken/Aaa.sh"
printf 'if then fi\n' > "$T/broken/Bbb.sh"
printf 'check zzz.after %s "$(echo yes)"\n' "'^yes$'" > "$T/broken/Zzz.sh"
out=$(POST_UPDATE_DIR="$T/broken" "$S" all </dev/null 2>&1); rc=$?
[[ $out == *"PASS zzz.after"* ]] && ok "a broken check file does not stop all" || bad "a broken check file does not stop all" "$out"
[[ $rc == 1 && $(tail -1 <<<"$out") == "FAILED: aaa.unset Bbb.file" ]] && ok "unset variable fails its check, unparsable file fails by name" || bad "unset variable fails its check, unparsable file fails by name" "rc=$rc $(tail -1 <<<"$out")"

echo "$PASS passed, $FAIL failed"
[[ $FAIL == 0 ]]
