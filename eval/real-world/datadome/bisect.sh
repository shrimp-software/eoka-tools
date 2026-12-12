#!/bin/bash
# Tripadvisor headless with one evasion script left out at a time (EOKA_EXP_SKIP, experiment build).
HERE="$(cd "$(dirname "$0")" && pwd)"
U="${U:-https://www.tripadvisor.com/Hotels-g60763-New_York_City_New_York-Hotels.html}"
for round in 1 2; do
  for v in headed base all media speech screen webgl navprops; do
    M=headless; [[ $v == headed ]] && M=headed
    s="bi-$RANDOM"
    if [[ $v == base || $v == headed ]]; then unset EOKA_EXP_SKIP; else export EOKA_EXP_SKIP=$v; fi
    eoka open "$U" --session "$s" --"$M" --json >/dev/null 2>&1
    sleep 25
    r=$(eoka eval --file "$HERE/probe.js" --session "$s" --"$M" --json | jq -c '{dd:.result.dd // .dd, nav:.result.nav // .nav, title:.result.title // .title}' 2>/dev/null)
    md=$(eoka eval '(async()=>(await navigator.mediaDevices.enumerateDevices()).length)()' --session "$s" --"$M" --json 2>/dev/null | head -c 200)
    echo "BISECT r$round $v $r media=$md"
    eoka close --session "$s" --"$M" >/dev/null 2>&1
  done
done
