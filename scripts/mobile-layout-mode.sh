# Print the CI matrix for an event, ref, base SHA and head SHA.
set -eu
event=$1
ref=$2
base=$3
head_sha=$4

case "$event:$ref" in
  pull_request:*) range="$base...$head_sha" ;;
  push:refs/heads/*) range="$base..$head_sha" ;;
  *) echo full; exit 0 ;;
esac

# Git evaluates paths directly, including both sides of a move. A missing base
# or failed comparison gets full coverage. Shared Rust code can render markup.
if [[ -n "$base" && -n "$head_sha" ]] &&
   git diff --quiet --no-renames "$range" -- src assets Dioxus.toml Cargo.toml Cargo.lock \
     docs/fonts ':(glob)docs/*.js' docs/gallery-states.json docs/style-gallery.html \
     ':(glob)scripts/tests/**/*.js' ':(glob)scripts/tests/**/*.html' ':(glob)scripts/tests/**/*.css' \
     scripts/tests/test_mobile_layout_mode.py scripts/mobile-layout-mode.sh scripts/capture-gallery.py \
     scripts/check-phone-gallery.js scripts/compare-phone-styles.js \
     package.json package-lock.json .github/workflows/ci.yml; then
  echo routine
else
  echo full
fi
