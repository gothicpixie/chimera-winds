#!/usr/bin/env bash
# Pass --harmonica before --install for the separate ChimeraWindsHarmonicaLab bundles.
# The default builds the didgeridoo into target/bundled: ChimeraWinds.clap, ChimeraWinds.vst3
# and ChimeraWinds.component. All three hold the same library: it exports clap_entry, and
# clap-wrapper adds the VST3 and AUv2 entry points. They're signed ad hoc, which is enough on the Mac
# that built them; another Mac would need a Developer ID signature and notarisation.
#
#   crates/chimera-winds-plugin/macos/build.sh            build
#   crates/chimera-winds-plugin/macos/build.sh --install  build, then copy into ~/Library/Audio/Plug-Ins
set -euo pipefail
cd "$(dirname "$0")/../../.."

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
# an AU's version: major, minor and patch in its top two bytes and the next two
au_version=$(echo "$version" | awk -F. '{ print $1 * 65536 + $2 * 256 + $3 }')
target=aarch64-apple-darwin
name=ChimeraWinds
feature_args=()
if [ "${1:-}" = "--harmonica" ]; then
  name=ChimeraWindsHarmonicaLab
  feature_args=(--features harmonica)
  shift
elif [ "${1:-}" = "--harmonica-v1" ]; then
  version=1.0.0
  au_version=65536
  name=ChimeraWindsHarmonicaV1
  feature_args=(--features harmonica-v1)
  shift
fi
out="${CARGO_TARGET_DIR:-target}/bundled"
here=crates/chimera-winds-plugin

cargo build -p chimera-winds-plugin --profile plugin --target "$target" --locked ${feature_args[@]+"${feature_args[@]}"}
lib="${CARGO_TARGET_DIR:-target}/$target/plugin/libchimera_winds_plugin.dylib"

mkdir -p "$out"
python3 "$here/notices.py" "$target" > "$out/THIRD-PARTY-LICENSES.txt"

bundle() { # extension, Info.plist template
  local dir="$out/$name.$1"
  rm -rf "$dir"
  mkdir -p "$dir/Contents/MacOS" "$dir/Contents/Resources"
  cp "$lib" "$dir/Contents/MacOS/$name"
  cp LICENSE "$out/THIRD-PARTY-LICENSES.txt" "$dir/Contents/Resources/"
  sed -e "s/@VERSION@/$version/g" -e "s/@AU_VERSION@/$au_version/g" "$here/macos/$2" > "$dir/Contents/Info.plist"
  if [ "$name" = ChimeraWindsHarmonicaLab ]; then
    sed -i '' -e "s/ChimeraWinds/$name/g" -e 's/chimera-winds\./chimera-winds.harmonica-lab./g' \
      -e 's/Chimera Winds</Chimera Winds Harmonica Lab</g' -e 's/Didgeridoo/Harmonica Lab/g' \
      -e 's/A didgeridoo/A harmonica/g' -e 's/>Didg</>HrLb</g' "$dir/Contents/Info.plist"
  elif [ "$name" = ChimeraWindsHarmonicaV1 ]; then
    sed -i '' -e "s/ChimeraWinds/$name/g" -e 's/chimera-winds\./chimera-winds.harmonica-v1./g' \
      -e 's/Chimera Winds</Chimera Winds Harmonica 1</g' -e 's/Didgeridoo/Harmonica 1/g' \
      -e 's/A didgeridoo/A harmonica/g' -e 's/>Didg</>HrV1</g' "$dir/Contents/Info.plist"
    install_name_tool -id "@rpath/$name" "$dir/Contents/MacOS/$name"
  fi
  printf 'BNDL????' > "$dir/Contents/PkgInfo"
  codesign --force --sign - "$dir"
  plutil -lint "$dir/Contents/Info.plist"
}
bundle clap Info.clap.plist
bundle vst3 Info.vst3.plist
bundle component Info.component.plist

if [ "${1:-}" = "--install" ]; then
  base="$HOME/Library/Audio/Plug-Ins"
  for pair in clap:CLAP vst3:VST3 component:Components; do
    mkdir -p "$base/${pair#*:}"
    rm -rf "${base:?}/${pair#*:}/$name.${pair%:*}"
    cp -R "$out/$name.${pair%:*}" "$base/${pair#*:}/"
  done
  # the AU registry caches what it has seen
  killall -9 AudioComponentRegistrar 2>/dev/null || true
  echo "installed into $base"
fi
