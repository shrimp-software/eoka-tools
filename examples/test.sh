#!/bin/sh
set -eu

examples=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
python3 "$examples/fixtures/serve.py" 8765 &
server=$!
trap 'kill $server; rm -rf "$work"' EXIT
site=http://127.0.0.1:8765
sleep 1

expect() {
  grep -q "$1" "$2" || { echo "missing \"$1\" in $2:"; cat "$2"; exit 1; }
}

cd "$work"
python3 "$examples/price-tracker/price_tracker.py" "$site/book.html" "$site/lamp.html" --below 100 > prices.txt || true
expect "A Light in the Attic *51.77  In stock (22 available)" prices.txt
expect "Arc Floor Lamp *129.00  In stock" prices.txt
expect "ALERT A Light in the Attic" prices.txt

mkdir -p node_modules/@cbxss
ln -s "$examples/../clients/node" node_modules/@cbxss/eoka
cp "$examples/job-apply/apply.mjs" "$examples/job-apply/applicant.json" .
printf '%%PDF-1.4\n%%%%EOF\n' > resume.pdf
node apply.mjs "$site/job.html" --submit > apply.txt || { cat apply.txt; exit 1; }
expect "✓ Resume: resume.pdf" apply.txt
expect "✓ Will you now or in the future require sponsorship" apply.txt
expect "Thank you for applying" apply.txt

SEARCH_URL="$site/html/?q=" sh "$examples/research/research.sh" "rust async runtimes" 2 > research.md
expect "^Source: \[Async Rust in 2026" research.md
expect "Pick the current-thread runtime" research.md
echo "examples ok"
