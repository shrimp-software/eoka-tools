#!/bin/bash
# DataDome matrix: which launch variant gets blocked from this IP.
# usage: run.sh <chrome-binary> [label-prefix] [variants...]
CHROME="$1"; P="${2:-chrome}"; shift 2; HERE="$(cd "$(dirname "$0")" && pwd)"
SITES="${SITES:-https://tls.peet.ws/api/all https://www.etsy.com/search?q=mug https://www.tripadvisor.com/Hotels-g60763-New_York_City_New_York-Hotels.html https://www.g2.com/products/slack/reviews https://www.footlocker.com/category/mens/shoes.html https://soundcloud.com/discover}"
UA="$(SETTLE_MS=1500 node "$HERE/raw.mjs" "$CHROME" ua about:blank --headless=new | python3 -c 'import json,sys;print(json.load(sys.stdin)["ua"])')"
UA="${UA/HeadlessChrome/Chrome}"
one() { local v="$1" u="$2"; local L=160; [[ $u == *peet* ]] && L=4000
  case "$v" in
    headed) TEXT_LEN=$L node "$HERE/raw.mjs" "$CHROME" "$P-$v" "$u" ;;
    headless) TEXT_LEN=$L node "$HERE/raw.mjs" "$CHROME" "$P-$v" "$u" --headless=new ;;
    headed-clean) TEXT_LEN=$L node "$HERE/raw.mjs" "$CHROME" "$P-$v" "$u" --disable-blink-features=AutomationControlled ;;
    headless-clean) TEXT_LEN=$L node "$HERE/raw.mjs" "$CHROME" "$P-$v" "$u" --headless=new "--user-agent=$UA" --disable-blink-features=AutomationControlled ;;
    headless-clean-big) TEXT_LEN=$L node "$HERE/raw.mjs" "$CHROME" "$P-$v" "$u" --headless=new "--user-agent=$UA" --disable-blink-features=AutomationControlled --window-size=1920,1080 ;;
    headless-ua) TEXT_LEN=$L node "$HERE/raw.mjs" "$CHROME" "$P-$v" "$u" --headless=new "--user-agent=$UA" ;;
  esac; }
for v in "${@:-headed headless headless-ua}"; do for v2 in $v; do for u in $SITES; do one "$v2" "$u"; done; done; done
