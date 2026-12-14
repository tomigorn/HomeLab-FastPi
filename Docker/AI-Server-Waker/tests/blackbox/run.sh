#!/usr/bin/env bash
# Black-box suite in a network-less throwaway container (ctest.sh).
#   run.sh [BIN] [unittest args]   BIN defaults to the binary copied out of ai-server-waker:local (or IMAGE=)
#   e.g. run.sh "" Gate PlugCycle
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
proj=$(cd "$here/../.." && pwd)
image=${BLACKBOX_IMAGE:-python:3.13-alpine}
bin=${1:-}
if [[ -n $bin && -f $bin ]]; then shift; else
  (($#)) && shift
  bin=$proj/rust/target-out/ai-server-waker
  mkdir -p "$(dirname "$bin")"
  cid=$(docker create "${IMAGE:-ai-server-waker:local}")
  docker cp "$cid:/ai-server-waker" "$bin" >/dev/null; docker rm "$cid" >/dev/null
fi
args=(-v "$here:/tests" -w /tests -e PYTHONDONTWRITEBYTECODE=1 -v "$(dirname "$(realpath "$bin")"):/sut" -e "SUT=/sut/$(basename "$bin")")
tests=(test_blackbox); (($#)) && tests=("${@/#/test_blackbox.}")
CTEST_TIMEOUT=${CTEST_TIMEOUT:-900} exec bash /usr/local/libexec/fastpi/ctest.sh "${args[@]}" --entrypoint python "$image" -m unittest -v "${tests[@]}"
