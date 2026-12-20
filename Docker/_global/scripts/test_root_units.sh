#!/usr/bin/env bash
# A unit that runs as root must not execute code pi can write (/home): root copies live in /usr/local/libexec/fastpi (install-root-scripts.sh, or a project install.sh that runs sudo install). Usage: scripts/test_root_units.sh
REPO=$(cd "$(dirname "$0")/../../.." && pwd)
INSTALLER="$REPO/Docker/_global/install-root-scripts.sh"
PASS=0; FAIL=0
ok()  { PASS=$((PASS+1)); echo "  ok   $1"; }
bad() { FAIL=$((FAIL+1)); echo "  FAIL $1 ${2:-}"; }
while IFS= read -r u; do
  rel=${u#"$REPO"/}; usr=$(sed -n 's/^User=//p' "$u" | tail -1)
  if [[ -z $usr || $usr == root ]]; then lines=$(grep -E '^Exec[A-Za-z]*=' "$u")
  else lines=$(grep -E '^Exec[A-Za-z]*=[-@:]*[+!]' "$u"); fi
  if grep -q '/home/' <<<"$lines"; then bad "$rel runs pi-writable code as root" "$(grep -m1 '/home/' <<<"$lines")"; continue; fi
  for p in $(grep -o '/usr/local/libexec/fastpi/[^ ]*' <<<"$lines" | sort -u); do
    if grep -qF -- "${p#/usr/local/libexec/fastpi/}" "$INSTALLER" 2>/dev/null; then ok "$rel: ${p##*/} installed by install-root-scripts.sh"
    elif by=$(git -C "$REPO" grep -lE -- "^[^#]*sudo install .*$p([[:space:]]|\$)" -- '*install.sh' | head -1) && [[ -n $by ]]; then ok "$rel: ${p##*/} installed by $by"
    else bad "$rel: $p" "not installed by install-root-scripts.sh or a project install.sh"; fi
  done
done < <(find "$REPO/Docker" "$REPO/Server" -name '*.service' -not -path '*/node_modules/*' 2>/dev/null | sort)
ok "scanned units"
echo "root-units: $PASS passed, $FAIL failed"; (( FAIL == 0 ))
