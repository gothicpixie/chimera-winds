#!/usr/bin/env bash
# Prove the release library builds with the lab and its weights absent.
set -euo pipefail
cd "$(dirname "$0")/../../.."
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
mkdir "$scratch/source"
rsync -a --exclude '*weights.rs' --exclude '/crates/chimera-winds-plugin/src/reed*' \
    Cargo.lock Cargo.toml crates vendor "$scratch/source/"
cd "$scratch/source"
export CARGO_TARGET_DIR="$scratch/target"
cargo build --offline --locked -p chimera-winds-plugin --target aarch64-apple-darwin \
    --profile plugin --lib --features harmonica-v1
lib="$CARGO_TARGET_DIR/aarch64-apple-darwin/plugin/libchimera_winds_plugin"
grep -q '/production/calibration.rs' "$lib.d"
if grep -Eq 'weights.rs|/src/reed(/|\.rs)' "$lib.d"; then exit 1; fi
otool -L "$lib.dylib"
