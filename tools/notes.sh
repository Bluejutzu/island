#!/bin/bash
# Prints what CHANGELOG.md says about a version: tools/notes.sh 1.2.3
set -euo pipefail
cd "$(dirname "$0")/.."
# in a release every line break shows, so what goes on in the next line is joined
awk -v want="## $1" '
  function put() { if (line != "") { print line; said = 1 } line = "" }
  /^## / { on = $0 == want; next }
  !on { next }
  /^$/ { put(); if (said) gap = 1; next }
  /^- / { put() }
  { if (gap && line == "") print ""; gap = 0; sub(/^ +/, ""); line = line == "" ? $0 : line " " $0 }
  END { put(); if (!said) { print "CHANGELOG.md says nothing about it" > "/dev/stderr"; exit 1 } }
' CHANGELOG.md
