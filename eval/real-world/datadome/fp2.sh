#!/bin/bash
# fp2.js through eoka headless and headed, and raw headless/headed Chrome, 2 rounds.
HERE="$(cd "$(dirname "$0")" && pwd)"; U="${FP_URL:-https://example.com/}"
for r in 1 2; do
for M in headless headed; do
  s="fp-$RANDOM"; eoka open "$U" --session "$s" --"$M" --json >/dev/null 2>&1; sleep 3
  echo "FP2 eoka-$M $(eoka eval --file "$HERE/fp2.js" --session "$s" --"$M" --json)"
  eoka close --session "$s" --"$M" >/dev/null 2>&1
done
done
