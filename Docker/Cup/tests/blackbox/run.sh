#!/usr/bin/env bash
# Black-box test: Cup must survive a registry 429 (fake registries + the cup binary in one network-less ctest.sh container).
# Usage: run.sh [IMAGE]   default: the image the compose file runs (weekly rebuild: rebuild-local.conf `test`, $IMAGE)
#        run.sh ghcr.io/sergi0g/cup:v3.6.0   -> red (exits on a 429)
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
proj=$(cd "$here/../.." && pwd)
image=${1:-${IMAGE:-$(docker compose -f "$proj/docker-compose.yaml" config --format json | python3 -c 'import json,sys; print(json.load(sys.stdin)["services"]["cup"]["image"])')}}
bin=$proj/tests/.bin/cup
mkdir -p "$(dirname "$bin")"
cid=$(docker create "$image")
trap 'docker rm "$cid" >/dev/null 2>&1 || true' EXIT
docker cp "$cid:/cup" "$bin" >/dev/null
echo "image under test: $image"
CTEST_TIMEOUT=${CTEST_TIMEOUT:-300} bash /usr/local/libexec/fastpi/ctest.sh -v "$here:/tests" -v "$(dirname "$bin"):/sut" -w /tests \
  -e PYTHONDONTWRITEBYTECODE=1 -e SUT=/sut/cup --entrypoint python python:3.13-alpine -m unittest -v test_blackbox
