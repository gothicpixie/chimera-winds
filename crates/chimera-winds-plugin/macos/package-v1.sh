#!/usr/bin/env bash
# Sign the v1 build and prepare a disk image. Submission is a separate step.
set -euo pipefail
cd "$(dirname "$0")/../../.."
: "${DEVELOPER_ID:?Set DEVELOPER_ID to the Developer ID Application identity}"
out="${CARGO_TARGET_DIR:-target}/bundled"
image="$out/Chimera-Winds-Harmonica-1.0.0-arm64.dmg"
test ! -e "$image"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp crates/chimera-winds-plugin/macos/Harmonica.txt "$stage/"
sign() {
    codesign --force --options runtime --timestamp --sign "$DEVELOPER_ID" "$1"
    codesign --verify --deep --strict --verbose=2 "$1"
}
for ext in component vst3 clap; do
    name="ChimeraWindsHarmonicaV1.$ext"
    ditto "$out/$name" "$stage/$name"
    sign "$stage/$name"
done
hdiutil create -volname "Chimera Winds Harmonica 1" -srcfolder "$stage" -format UDZO "$image"
sign "$image"
echo "$image"
