#!/bin/sh
# Warns about Rust source files exceeding 1,000 lines (matching Nyra's bar).
set -e
warn=0
for f in $(find crates apps -name '*.rs' | sort); do
  lines=$(wc -l < "$f")
  if [ "$lines" -gt 1000 ]; then
    echo "WARN: $f has $lines lines (> 1000)"
    warn=1
  fi
done
if [ "$warn" -eq 0 ]; then
  echo "file-size check: all Rust source files <= 1000 lines"
fi
