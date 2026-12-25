#!/usr/bin/env bash
# Runs the SDK suites and the example agents against real Chrome, all at once,
# then prints each one's log and fails if any of them failed.
set -euo pipefail

logs=$(mktemp -d)
names=()
pids=()

start() {
  names+=("$1")
  shift
  "$@" >"$logs/${#pids[@]}" 2>&1 &
  pids+=("$!")
}

examples_suite() {
  EOKA_SERVER_BIN="$PWD/target/debug/eoka-server" PATH="$PWD/target/debug:$PATH" xvfb-run -a sh examples/test.sh
}

# The examples import the Python SDK, so it is installed before any suite starts.
python -m pip install --disable-pip-version-check -q pytest==9.2.0 -e clients/python

start "Node tests with native artifacts and real Chrome" \
  xvfb-run -a mise exec -- node --test clients/node/tests/*.test.mjs
start "Go race and real-browser tests" go -C clients/go test -race -count=1 ./...
start "Python real-browser tests" \
  xvfb-run -a python -m pytest -q clients/python/tests/test_real_browser.py
start "Example agents against local fixtures" examples_suite

failed=0
for i in "${!pids[@]}"; do
  status=0
  wait "${pids[$i]}" || status=$?
  echo "::group::${names[$i]} (exit $status, after ${SECONDS}s)"
  cat "$logs/$i"
  echo "::endgroup::"
  if [ "$status" -ne 0 ]; then
    echo "::error::${names[$i]} failed with exit code $status"
    failed=1
  fi
done
exit "$failed"
