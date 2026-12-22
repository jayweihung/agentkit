#!/bin/bash
# The macOS kit-rs of CI_SHA, left in CI_OUT with its sha256: the one a release takes, never built on a person's account.
# No dependencies, so nothing is fetched. /bin/bash 3.2
set -euo pipefail
cd "$(dirname "$0")/../.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
[ "$(git rev-parse HEAD)" = "$CI_SHA" ] || { echo "NOTE: HEAD is not $CI_SHA"; exit 1; }
(cd rs && KIT_COMMIT=$CI_SHA nice -n 10 cargo build --release --locked --offline -q -j 4) || { echo "NOTE: kit-rs did not build"; exit 1; }
f=rs/target/release/kit-rs n=kit-rs-darwin-aarch64
[ "$(uname -m)" = arm64 ] && [ "$("$f" --commit)" = "$CI_SHA" ] || { echo "NOTE: what was built is not $CI_SHA for arm64"; exit 1; }
cp "$f" "$CI_OUT/$n" && (cd "$CI_OUT" && shasum -a 256 "$n" > sha256.txt)
echo "NOTE: kit-rs ${CI_SHA:0:7} built, sha256 $(cut -c1-12 "$CI_OUT/sha256.txt")"
