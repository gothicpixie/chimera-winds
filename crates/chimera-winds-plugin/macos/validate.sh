#!/usr/bin/env bash
# Check the bundles build.sh --install put in place, as macOS hosts load them: Apple's auval runs
# its whole pass on the AU, then au_play.swift plays the AU through Apple's own host stack
# (AVAudioEngine, offline) and checks what it hears. auval's full report goes to a log.
#
#   crates/chimera-winds-plugin/macos/validate.sh [--harmonica] [out.wav]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
log=$(mktemp -t chimera-winds-auval)

subtype=Didg
if [ "${1:-}" = --harmonica-v1 ]; then subtype=HrV1; fi
if [ "${1:-}" = --harmonica ]; then subtype=HrLb; fi

# the registry takes a moment to notice a new component
for _ in $(seq 1 15); do
  auval -a 2>/dev/null | grep "$subtype Gpix" >/dev/null && break
  sleep 2
done
auval -a 2>/dev/null | grep "$subtype Gpix" || { echo "the AU registry doesn't list $subtype"; exit 1; }

if auval -v aumu "$subtype" Gpix >"$log" 2>&1 && grep -q "AU VALIDATION SUCCEEDED" "$log"; then
  echo "auval: AU VALIDATION SUCCEEDED ($(grep -c WARNING "$log" || true) warnings; report in $log)"
  grep WARNING "$log" || true
else
  echo "auval failed; report in $log"
  grep -E "FAIL|ERROR|WARNING" "$log" || true
  exit 1
fi

# clap-wrapper's own log lines go to stdout too; keep what the check says
swift -O "$here/au_play.swift" "$@" | grep -v '\[clap-wrapper\]'
exit "${PIPESTATUS[0]}"
