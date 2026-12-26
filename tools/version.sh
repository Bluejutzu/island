#!/bin/bash
# Changes the version of the island, and moves what is next in CHANGELOG.md there:
# tools/version.sh 1.2.3
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
sed -i "0,/^version = .*/s//version = \"$1\"/" Cargo.toml
sed -i "/^name = \"island\"/{n;s/.*/version = \"$1\"/}" Cargo.lock
day=$(LC_ALL=C date -u "+%-d %B %Y")
grep -q "^## $1," CHANGELOG.md || sed -i "s/^## Next$/## Next\n\n## $1, $day/" CHANGELOG.md
