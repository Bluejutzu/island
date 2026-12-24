#!/bin/bash
# Changes the version of the island: tools/version.sh 1.2.3
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $1 =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
sed -i "0,/^version = .*/s//version = \"$1\"/" Cargo.toml
sed -i "/^name = \"island\"/{n;s/.*/version = \"$1\"/}" Cargo.lock
