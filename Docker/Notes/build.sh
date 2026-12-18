#!/usr/bin/env bash
# Builds $NOTES_DIR (private, outside this repo) into $NOTES_DIR/www with the Wiki's pinned MkDocs Material image (non-root, no capabilities, strict).
# A page saved while a build runs is built too: notes-build.path drops changes while the service is active, so the build repeats (at most MAX_RUNS) until nothing changed during it.
set -euo pipefail
cd "$(dirname "$0")"
NOTES_DIR=${NOTES_DIR:-$(sed -n 's/^NOTES_DIR=//p' .env)}
MAX_RUNS=3
# written by gen-pages.sh, so they change during every build
GENERATED='^docs/(recent\.md|hardware-inventory\.md|claude/(batches/index\.md|reports/index\.md|roadmaps/.*|open-questions\.md|due-dates\.md))$'

build_once() {
  local image
  image=$(sed -n 's/^IMAGE=//p' ../Wiki/build.sh)
  ./check-format.sh
  ./gen-pages.sh "$NOTES_DIR"
  mkdir -p "$NOTES_DIR/www"
  [ "$(stat -c %u "$NOTES_DIR/www")" = 65059 ] || sudo chown 65059:1000 "$NOTES_DIR/www"
  docker run --rm --user 65059:65059 --cap-drop ALL --security-opt no-new-privileges:true \
    --read-only --tmpfs /tmp \
    -v "$NOTES_DIR:/docs:ro" -v "$NOTES_DIR/www:/out" -v "$PWD/tags:/tags:ro" \
    --entrypoint mkdocs "$image" build --strict --clean -f /docs/mkdocs.yml -d /out
}

changed_since() {
  (cd "$NOTES_DIR" && find docs mkdocs.yml -newer "$1" -type f 2>/dev/null) | grep -Ev "$GENERATED" | head -1 || true
}

stamp=$(mktemp)
trap 'rm -f "$stamp"' EXIT
for run in $(seq 1 "$MAX_RUNS"); do
  touch "$stamp"
  if [ -n "${NOTES_BUILD_STEP:-}" ]; then "$NOTES_BUILD_STEP"; else build_once; fi
  late=$(changed_since "$stamp")
  [ -z "$late" ] && exit 0
  echo "build.sh: $late changed during build $run, building again"
done
echo "build.sh: pages still changing after $MAX_RUNS builds; the next save builds again"
