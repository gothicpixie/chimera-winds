# Chimera Winds Harmonica 1.0.0

See the [installation and playing guide](../crates/chimera-winds-plugin/macos/Harmonica.txt). The release targets native Apple silicon hosts. It has separate CLAP, VST3 and AUv2 identities. Keep [Harmonica Lab](harmonica.md) for older sessions.

## Signal path

MIDI drives a shared human airway and ten pairs of reeds. The release interpolates fixed-point tables for hand closure, slide timing and energy, bend posture, attack motion and the optional Dynamic reed response. The latter samples the response to steady pressure over the first 400 ms. Under fast pressure changes it approximates the lab's recurrent state. It cannot recover a missing performance from audio.

The amp follows the physical model. It blends biased saturation, a treble-dependent speaker response and filtered turbulence gated by the reed envelope. Amp at zero passes the physical output unchanged. Both tunings are built at activation. A tuning change waits for release and the tail before the next note starts.

The Rust build uses the checked-in calibration constants. No ML inference, reference audio, Python, sample bank, GPU or network service is required by the instrument. To regenerate the tables from the included Lab weights, install NumPy and run `python3 research/harp/distill.py` from the root. The file it writes is `crates/chimera-winds-plugin/src/production/calibration.rs`.

## Build and verify

Run from the repository root with dependencies cached and the macOS toolchain installed.

```sh
plugin=crates/chimera-winds-plugin
CARGO_NET_OFFLINE=true make verify
"$plugin/macos/check-v1.sh"
"$plugin/macos/build.sh" --harmonica-v1
```

The isolation check builds a separate copy without research, neural weight sources or the lab reed controller. To test a local build add `--install` to the build command. This replaces the local v1 installation with ad hoc signed copies. To validate a release candidate instead, install the signed copies from its disk image.

```sh
base="$HOME/Library/Audio/Plug-Ins"
name=ChimeraWindsHarmonicaV1
"$plugin/macos/validate.sh" --harmonica-v1
export WINDS_CLAP_BINARY="$base/CLAP/$name.clap/Contents/MacOS/$name"
cargo test --locked -p chimera-winds-plugin --features harmonica-v1 --test clap_host
cargo test --locked -p chimera-winds-plugin --features harmonica-v1 --test clap_host callback_budget -- --ignored --nocapture
```

To check VST3 playback, open the MIDI examples from the release in a native Apple silicon host. Choose the C harp, set the project to 120 BPM, enable Bend Posture and set Bend Range to 3. Compare your playback with the included WAVs. Listen for the sustained draw bend in Low Tide and the return to a chord in Switchback.

The internal benchmark also used two archived scores, Hook and Breakneck. The source package omits the research archive and reference recordings. The Rust tests and plugin builds use the included source.

## Measurements on Apple M5

- Apple auval passed with a warning that the preset name was not retained in retrieved class data. The Audio Unit played B4, its bend to A4 and C5 within 15 cents and released to silence.
- The signed CLAP passed at 44.1, 48 and 96 kHz. A D-harp attack crossed 0.001 amplitude 58 samples after note-on at 48 kHz. This includes natural attack time and excludes host and device buffering.
- At 48 kHz with 128 frames, a three-note grip used 21.5% of a callback period in median thread CPU and 44.6% at p99. Two runs had one and two elapsed times over budget respectively, each across 3,000 callbacks. Under heavy concurrent builds 136 of 3,000 exceeded it. The host benchmark includes buffer setup and runs without real-time scheduling. Use a larger buffer under load. The engine tests check allocations and block independence separately.
- The signed VST3 rendered 95 seconds of MIDI. Process CPU time was 30–35% of audio duration across the four runs. Offline renders can take longer than playback under contention.
- Hook at 23.90–24.90 s measured 1.20 cents median absolute error against the isolated reference. The bent return at 25.00–25.70 s measured 11.57 cents and 34.64 cents at p90. The held note's third harmonic reached −8.5 dBc. The high register still sounds bright. These measurements use a reference-derived score and cannot demonstrate generalization by themselves.
- Breakneck differed from the earlier render by 0.33 cents at the median and 4.70 cents at p95 across 3,736 matched voiced frames. This measures pitch stability relative to that baseline.

## Distribution

After building, set DEVELOPER_ID to the Developer ID Application identity and run
`crates/chimera-winds-plugin/macos/package-v1.sh`. The script signs only the three v1 bundles and a new disk image. It refuses to overwrite an existing image. Before distribution submit the image to Apple, confirm Accepted, staple the ticket, then validate the stapled image and regenerate its checksum.

```sh
image="${CARGO_TARGET_DIR:-target}/bundled/Chimera-Winds-Harmonica-1.0.0-arm64.dmg"
xcrun notarytool submit "$image" --keychain-profile "$PROFILE" --wait
# Continue after Accepted.
xcrun stapler staple "$image"
xcrun stapler validate "$image"
spctl --assess --type open --context context:primary-signature --verbose "$image"
shasum -a 256 "$image"
```
