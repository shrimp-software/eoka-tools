#!/bin/bash
# Headless Tripadvisor: emulated values in the top frame vs the DataDome interstitial iframe (isolated worlds).
HERE="$(cd "$(dirname "$0")" && pwd)"
U="${U:-https://www.tripadvisor.com/Hotels-g60763-New_York_City_New_York-Hotels.html}"
for M in headless headed; do
  s="if-$RANDOM"
  eoka open "$U" --session "$s" --"$M" --json >/dev/null 2>&1; sleep 8
  echo "IFP $M top $(eoka eval --file "$HERE/ifp.js" --session "$s" --"$M" --json | head -c 900)"
  echo "IFP $M frame $(eoka frame-eval 'iframe[src*="captcha-delivery"]' "(() => { $(cat "$HERE/ifp.js") })()" --session "$s" --"$M" --json | head -c 900)"
  eoka close --session "$s" --"$M" >/dev/null 2>&1
done
