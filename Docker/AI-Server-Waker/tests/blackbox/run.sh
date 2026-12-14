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
# Throwaway test CA: server cert for ai-server.lan, client cert CN=waker, and a server cert from a foreign CA.
certs=$proj/rust/target-out/test-certs
mkdir -p "$certs"
gen() { openssl genpkey -algorithm EC -pkeyopt ec_paramgen_curve:P-256 -out "$certs/$1.key" 2>/dev/null; }
leaf() { # name ca eku [san]
  gen "$1"
  openssl req -new -key "$certs/$1.key" -subj "/CN=$1" 2>/dev/null |
    openssl x509 -req -CA "$certs/$2.crt" -CAkey "$certs/$2.key" -CAcreateserial -days 2 -out "$certs/$1.crt" \
      -extfile <(echo "extendedKeyUsage=$3"; [[ -n ${4:-} ]] && echo "subjectAltName=$4") 2>/dev/null
}
for ca in ca foreign-ca; do gen $ca; openssl req -x509 -new -key "$certs/$ca.key" -subj "/CN=$ca" -days 2 -out "$certs/$ca.crt" 2>/dev/null; done
leaf server ca serverAuth DNS:ai-server.lan
leaf waker ca clientAuth
leaf foreign foreign-ca serverAuth DNS:ai-server.lan
chmod 755 "$certs"; chmod 644 "$certs"/*
args=(-v "$here:/tests" -v "$certs:/certs" -e CERTS=/certs -w /tests -e PYTHONDONTWRITEBYTECODE=1 -v "$(dirname "$(realpath "$bin")"):/sut" -e "SUT=/sut/$(basename "$bin")")
tests=(test_blackbox); (($#)) && tests=("${@/#/test_blackbox.}")
CTEST_TIMEOUT=${CTEST_TIMEOUT:-900} exec bash /usr/local/libexec/fastpi/ctest.sh "${args[@]}" --entrypoint python "$image" -m unittest -v "${tests[@]}"
