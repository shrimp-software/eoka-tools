#!/bin/sh
set -eu

question=${1:?usage: ./research.sh "question" [pages]}
pages=${2:-3}
search=${SEARCH_URL:-https://html.duckduckgo.com/html/?q=}
eoka="eoka --session research-$$"
trap '$eoka close >/dev/null 2>&1 || true' EXIT

results='{"type":"array","items":{"type":"object","properties":{"title":{"type":"string"},"url":{"type":"string"}}}}'

$eoka open "$search$(jq -rn --arg q "$question" '$q|@uri')" >/dev/null
origin=$($eoka info --json | jq -r '.data.url | capture("^(?<o>[a-z]+://[^/]+)").o')
links=$($eoka extract --json --schema "$results" |
  jq -r --arg origin "$origin" --argjson n "$pages" '
    .data.data[:$n][] | .url | if startswith("//") then "https:" + . elif startswith("/") then $origin + . else . end')

printf '# %s\n\n' "$question"
for link in $links; do
  $eoka open "$link" >/dev/null || continue
  $eoka read --json --max-chars 6000 | jq -r '.data | "---\n\nSource: [\(.title)](\(.url))\n\n\(.text)\n"'
done
