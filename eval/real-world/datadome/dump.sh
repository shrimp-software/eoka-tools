#!/bin/bash
# Capture the interstitial URL from a headless visit, then dump what the
# interstitial collects in headless and headed Chrome. usage: dump.sh <chrome>
C="$1"; HERE="$(cd "$(dirname "$0")" && pwd)"; SITE="${SITE:-https://www.etsy.com/search?q=mug}"
UA="$(SETTLE_MS=1500 node "$HERE/raw.mjs" "$C" ua about:blank --headless=new | python3 -c 'import json,sys;print(json.load(sys.stdin)["ua"])')"; UA="${UA/HeadlessChrome/Chrome}"
F=(--disable-blink-features=AutomationControlled "--user-agent=$UA" --window-size=1280,900)
node "$HERE/dump.mjs" "$C" site-headless "$SITE" --headless=new "${F[@]}" | tee /tmp/site.txt
I="$(grep -m1 ' HREF https://geo.captcha-delivery.com/interstitial' /tmp/site.txt | sed 's/.* HREF //')"
[[ -z "$I" ]] && { echo "no interstitial"; exit 0; }
node "$HERE/dump.mjs" "$C" int-headless "$I" --headless=new "${F[@]}"
node "$HERE/dump.mjs" "$C" int-headed "$I" "${F[@]}"
