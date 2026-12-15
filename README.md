![Chimera Winds. A wireframe CHIMERA head cups a harmonica in both hands.](docs/art/chimera-winds.jpg)

# Chimera Winds

Hold C4, E4 and G4 on the harmonica. Lift E4 and the player's tongue covers the middle hole while the two outer reeds keep sounding. Play D5 and the player has to reverse the breath.

Chimera Winds connects a harmonica or a didgeridoo to the simulated airway in [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth). The same lungs, tongue and lips drive both instruments. The plugins synthesize sound on the CPU. Harmonica 1 runs offline without a sample library or neural inference.

## Play Harmonica 1

The [Harmonica 1.0.0 release](https://github.com/gothicpixie/chimera-winds/releases) includes AUv2, VST3 and CLAP plugins for native Apple silicon hosts. Open the disk image and follow the [installation guide](crates/chimera-winds-plugin/macos/Harmonica.txt). The examples ZIP pairs two short MIDI scores with recordings of the plugin.

Start with the C harmonica. Pull the pitch wheel down on B4 to bend it to A4. Close the hands with the mod wheel, then open them as you release the bend. For a D harmonica, turn on D Harp before you play.

| Instrument | Where to start |
| --- | --- |
| Harmonica 1 | [MIDI controls](crates/chimera-winds-plugin/macos/Harmonica.txt) and [measurements](docs/harmonica-v1.md) |
| Didgeridoo | [Build the plugin](#didgeridoo-plugin) or play a D2 drone with the command below |
| Harmonica Lab | [Research controls and Rust examples](docs/harmonica.md) for experiments and older sessions |

## Build from source

Use Rust 1.94.1 or a compatible stable release, Git and Make. The macOS bundles also need Xcode command line tools, CMake and Python 3. The first build downloads public dependencies. The [airway engine](vendor/chimera/README.md) is included.

```sh
cargo fetch --locked
make verify
cargo run --release -p chimera-winds --example harmonica -- harmonica.wav
cargo run --release -p chimera-winds --example probe -- 73.42
cargo run --release -p chimera-winds --example demo -- demo.wav
```

On Apple silicon, build the three Harmonica 1 bundles in `target/bundled` with the following command.

```sh
crates/chimera-winds-plugin/macos/build.sh --harmonica-v1
```

The local build uses ad hoc signing. Use the notarized release for installation on another Mac. The [contribution guide](CONTRIBUTING.md) covers tests and bug reports.

## Didgeridoo examples

Run `groove` for eight bars of vowel changes, accents and tongue stops. Use `resonances` and `tune` to compare the drone with the bore's resonances. The `sweep` and `lipsweep` examples vary the embouchure, `mouths` measures the effect of tongue position and `bench` reports CPU time.

## Didgeridoo plugin

```sh
crates/chimera-winds-plugin/macos/build.sh             # target/bundled/ChimeraWinds.{clap,vst3,component}
crates/chimera-winds-plugin/macos/build.sh --install   # and copy them into ~/Library/Audio/Plug-Ins
crates/chimera-winds-plugin/macos/validate.sh          # then auval, and the AU played and checked
```

It shows up as **Chimera Winds Didgeridoo** by gothicpixie. It is a mono instrument with no
editor. The host shows its parameters.

| Play | What it does |
| --- | --- |
| A key | Cuts the bore for the note, and the velocity sets the breath. Notes outside A1–F♯3 move by octaves into that range. While it is held the instrument plays its rhythm, starting from the first beat on each new phrase. |
| A second key while the first is held | Slides to it on the same breath at the Glide speed. Release the second key to slide back. |
| Sustain pedal (CC 64) | Keeps blowing after the keys are up. |
| Breath controller (CC 2), expression (CC 11) | Scale the breath. At zero the drone stops. |
| Aftertouch | Blows up to 40% harder. |
| Mod wheel (CC 1) | Past halfway, the lips tighten into the toot. |
| CC 74 | Moves the tongue from "oo" to "ee". |
| Pitch wheel | Bends the bore, two semitones each way unless Bend Range says otherwise. |

Rhythm starts on. It controls the tongue and breath while you play. With Sync on, the pattern follows the host tempo. Otherwise the Tempo knob sets the speed from 60 to 200 BPM. The mod wheel still triggers a toot during the pattern.

Turn Rhythm off to hold a steady drone. Move the tongue with Mouth or CC 74. The last change wins. Toot and the mod wheel work the same way. Breath sets lung pressure at full breath from 8 to 20 cmH₂O.

To render a held note outside a host, run this command.

```sh
cargo run --release -p chimera-winds-plugin --example hold -- hold.f32   # one key held, 16 s, raw floats at 48 kHz
```

The bore simulation stops about two seconds after the last note and wakes on the next key press.

## Credits and license

Chimera Winds is an independent project. Jameson Hodge wrote [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth). Its authors have no affiliation with this project and do not endorse it.

The Winds code uses the [MIT license](LICENSE). The [engine notice](vendor/chimera/LICENSE) and [source credits](NOTICE.md) travel with the source. Plugin bundles include their dependency notices.
