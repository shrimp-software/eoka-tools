#!/bin/bash
# eoka (experimental build with EOKA_DD_HOOK) on a DataDome site: dump the
# check's API reads from inside the captcha iframe. usage: dumpe.sh headless|headed label
M="$1"; L="$2"; HERE="$(cd "$(dirname "$0")" && pwd)"; SITE="${SITE:-https://www.tripadvisor.com/Hotels-g60763-New_York_City_New_York-Hotels.html}"
s="dh-$RANDOM"
EOKA_DD_HOOK="$HERE/hookw.js" eoka open "$SITE" --session "$s" --"$M" --json >/dev/null 2>&1
last=""
for i in $(seq 1 30); do
  r="$(eoka frame-eval 'iframe[src*="captcha-delivery"]' "return document.documentElement.getAttribute('data-ddlog')" --session "$s" --"$M" --json 2>/dev/null)"
  [[ "$r" == *'"ok":true'* && "$r" != *'"data":null'* ]] && last="$r"
  sleep 0.7
done
echo "DUMP $L ${last:-none} TITLE $(eoka eval 'document.title' --session "$s" --"$M" --json)"
eoka close --session "$s" --"$M" >/dev/null 2>&1
