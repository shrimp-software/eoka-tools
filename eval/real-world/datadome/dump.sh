#!/bin/bash
# Capture an interstitial URL from a headless visit, then log every browser
# API the interstitial reads, with its value, in headless and headed Chrome.
C="$1"; HERE="$(cd "$(dirname "$0")" && pwd)"; SITE="${SITE:-https://www.etsy.com/search?q=mug}"
UA="$(SETTLE_MS=1500 node "$HERE/raw.mjs" "$C" ua about:blank --headless=new | python3 -c 'import json,sys;print(json.load(sys.stdin)["ua"])')"; UA="${UA/HeadlessChrome/Chrome}"
F=(--disable-blink-features=AutomationControlled "--user-agent=$UA" --window-size=1280,900)
node "$HERE/dump.mjs" "$C" site-headless "$SITE" --headless=new "${F[@]}" > /tmp/site.txt
I="$(grep -m1 ' R ' /tmp/site.txt >/dev/null; grep -o 'https://geo.captcha-delivery.com/interstitial/[^ ]*' /tmp/site.txt | head -1)"
[[ -z "$I" ]] && { echo "no interstitial"; head -5 /tmp/site.txt; exit 0; }
node "$HERE/dump.mjs" "$C" int-headless "$I" --headless=new "${F[@]}"
node "$HERE/dump.mjs" "$C" int-headed "$I" "${F[@]}"
