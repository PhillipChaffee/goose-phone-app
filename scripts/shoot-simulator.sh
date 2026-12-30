#!/usr/bin/env bash
set -euo pipefail
name=${1:?usage: shoot-simulator.sh <name>}
out="$(cd "$(dirname "$0")/.." && pwd)/docs/images/$name.png"
xcrun simctl io booted screenshot "$out" >/dev/null
echo "$out  ($(du -h "$out" | cut -f1))"
