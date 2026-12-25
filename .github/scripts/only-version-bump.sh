#!/usr/bin/env bash
# Succeeds when the release pipeline's files differ between two commits only
# by the release version, so there is nothing new to qualify.
# Usage: only-version-bump.sh <base> <head>
set -euo pipefail

base=$1
head=$2
version_files='^clients/node/(package\.json|package-lock\.json|release-manifest\.json)$'
pipeline=(clients/node/scripts clients/node/package.json clients/node/package-lock.json
  clients/node/release-manifest.json .github/workflows/qualify-node-release.yml
  .github/workflows/release.yml)

version() { git show "$1:clients/node/package.json" | jq -er .version; }
without_version() { git show "$1:$2" | sed "s/\"${3//./\\.}\"/\"VERSION\"/g"; }

old=$(version "$base")
new=$(version "$head")
changed=$(git diff --name-only "$base" "$head" -- "${pipeline[@]}")
for file in $changed; do
  [[ "$file" =~ $version_files ]] || { echo "$file changed"; exit 1; }
  if ! diff <(without_version "$base" "$file" "$old") <(without_version "$head" "$file" "$new"); then
    echo "$file changed beyond the version"
    exit 1
  fi
done
echo "Only the release version changed ($old to $new)."
