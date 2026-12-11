#!/bin/bash
# Fingerprint dump on a neutral page: eoka headless, eoka headed, clean headed Chrome.
HERE="$(cd "$(dirname "$0")" && pwd)"; U="${FP_URL:-https://example.com/}"
for M in headless headed; do
  s="fp-$RANDOM"; eoka open "$U" --session "$s" --"$M" --json >/dev/null 2>&1; sleep 3
  echo "FP eoka-$M $(eoka eval --file "$HERE/fp.js" --session "$s" --"$M" --json)"
  eoka close --session "$s" --"$M" >/dev/null 2>&1
done
[[ -n "$CHROME" ]] && echo "FP stock-headed-clean $(SETTLE_MS=4000 FP_FILE="$HERE/fp.js" node "$HERE/raw.mjs" "$CHROME" x "$U" --disable-blink-features=AutomationControlled)"
