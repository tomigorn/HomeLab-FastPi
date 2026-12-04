#!/usr/bin/env bash
# Tests for ../build.sh: a page saved while a build runs gets built too (the path unit drops changes while the build is active).
set -uo pipefail
BUILD="$(dirname "$0")/../build.sh"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
fails=0

# run <name> <expected builds> <what the fake build touches on each run: none|once|always|generated>
run() {
  local n="$tmp/$1" count
  mkdir -p "$n/docs/claude"
  printf '# A\n' > "$n/docs/a.md"
  cat > "$tmp/step-$1.sh" <<EOF
#!/usr/bin/env bash
c=\$(cat "$n/count" 2>/dev/null || echo 0); c=\$((c + 1)); echo "\$c" > "$n/count"
sleep 1
case "$3" in
  once) [ "\$c" = 1 ] && printf '# A2\n' > "$n/docs/a.md" ;;
  always) printf '# A%s\n' "\$c" > "$n/docs/a.md" ;;
  generated) printf '# Recent %s\n' "\$c" > "$n/docs/recent.md"; printf '# Inv %s\n' "\$c" > "$n/docs/hardware-inventory.md"; printf '# Open\n' > "$n/docs/claude/open-questions.md" ;;
esac
exit 0
EOF
  chmod +x "$tmp/step-$1.sh"
  NOTES_DIR="$n" NOTES_BUILD_STEP="$tmp/step-$1.sh" bash "$BUILD" > "$tmp/out-$1" 2>&1
  local code=$?
  count=$(cat "$n/count" 2>/dev/null || echo 0)
  if [ "$code" = 0 ] && [ "$count" = "$2" ]; then echo "ok   $1 ($count builds)"
  else echo "FAIL $1: $count builds (want $2), exit $code"; sed 's/^/    /' "$tmp/out-$1"; fails=$((fails + 1)); fi
}

run quiet 1 none
run saved-during-build 2 once
run keeps-changing 3 always
run only-generated-pages 1 generated

[ "$fails" = 0 ] && echo "all ok" || { echo "$fails failed"; exit 1; }
