#!/usr/bin/env bash
# Fail when Chrome or an eoka process (CLI daemon, shared-Chrome host,
# eoka-mcp, eoka-server) outlives the tests: every suite must leave nothing
# running on a developer's machine. Waits for idle exits that are still due.
set -euo pipefail

leftovers() {
  ps -axo pid=,ppid=,etime=,comm= | awk '{ c = tolower($4) } c ~ /chrome/ || c ~ /^eoka/'
}

for _ in $(seq 1 ${WAIT_SECONDS:-45}); do
  [ -z "$(leftovers)" ] && exit 0
  sleep 1
done
echo "::error::Processes outlived the tests:"
ps -axo pid=,ppid=,etime=,args= | awk '{ a = tolower($0) } a ~ /chrome|eoka/' | grep -v leftover-processes | cut -c1-300
exit 1
