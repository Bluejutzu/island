#!/bin/bash
# Prints what CHANGELOG.md says about a version: tools/notes.sh 1.2.3
set -euo pipefail
cd "$(dirname "$0")/.."
# in a release every line break shows, so what goes on in the next line is joined
awk -v v="$1" '
  function put() { if (line != "") { print line; said = 1 } line = "" }
  /^## / { on = $0 == "## " v || index($0, "## " v ",") == 1; next }
  !on { next }
  /^$/ { put(); if (said) gap = 1; next }
  /^(- |### )/ { put() }
  # a release has no folder with pictures beside it
  { gsub(/\]\(docs\//, "](https://raw.githubusercontent.com/Bluejutzu/island/v" v "/docs/") }
  { if (gap && line == "") print ""; gap = 0; sub(/^ +/, ""); line = line == "" ? $0 : line " " $0 }
  END { put(); if (!said) { print "CHANGELOG.md says nothing about it" > "/dev/stderr"; exit 1 } }
' CHANGELOG.md
