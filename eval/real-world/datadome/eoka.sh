#!/bin/bash
# eoka CLI over the same sites. usage: eoka.sh headless|headed
M="${1:-headless}"; HERE="$(cd "$(dirname "$0")" && pwd)"
SITES="${SITES:-https://tls.peet.ws/api/all https://www.etsy.com/search?q=mug https://www.tripadvisor.com/Hotels-g60763-New_York_City_New_York-Hotels.html https://www.g2.com/products/slack/reviews https://www.footlocker.com/category/mens/shoes.html https://soundcloud.com/discover}"
for u in $SITES; do
  s="dd-$RANDOM"
  eoka open "$u" --session "$s" --"$M" --json >/dev/null 2>&1
  sleep 12
  if [[ $u == *peet* ]]; then
    echo "{\"label\":\"eoka-$M\",\"url\":\"$u\",\"peet\":$(eoka eval 'document.body.innerText' --session "$s" --"$M" --json)}"
  else
    echo "{\"label\":\"eoka-$M\",\"url\":\"$u\",\"r\":$(eoka eval --file "$HERE/probe.js" --session "$s" --"$M" --json)}"
  fi
  eoka close --session "$s" --"$M" >/dev/null 2>&1
done
