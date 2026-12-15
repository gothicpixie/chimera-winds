# Chimera Winds

**Play a harmonica or didgeridoo from a MIDI keyboard or the piano roll in your music software.** Chimera Winds is a pair of virtual instruments for Apple silicon Macs and a Rust library for making sound in your own programs.

![A wireframe CHIMERA head cups a harmonica in both hands.](docs/art/chimera-winds.jpg)

Chimera Winds uses physical modeling to simulate both the player and the instrument. [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth) models the air moving from the lungs past the tongue and lips. The same airflow drives the instrument in real time. On harmonica, the player can draw air in or blow it out. On didgeridoo, the lips buzz against a column of air inside the tube.

A harmonica chord works only if the player can reach the holes and sound the reeds on the same breath. On didgeridoo, hold a single key and the player's tongue and breath put a rhythm into the drone.

## Hear it first

These four-bar examples use the default plugin settings at 120 BPM. Listen to the MP3 or download the MIDI file to try the same part in your own session.

| Instrument | What to listen for | Files |
| --- | --- | --- |
| Ten-hole harmonica in C | A bend down to A, a chord that loses its middle note at 3 s, then a slide and a change in tone as the hands close | [Audio](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mp3) · [MIDI](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mid) |
| Didgeridoo | A pulsing D drone slides up to A and back. At five seconds the lips tighten for a short high toot. | [Audio](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/didgeridoo.mp3) · [MIDI](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/didgeridoo.mid) |

## Get the instruments

The plugins run inside a music app that hosts AUv2, VST3 or CLAP instruments. They take MIDI in and produce audio. You can draw every note and controller change with a mouse. You don't need a microphone, a breath controller or a separate CHIMERA installation. Both instruments run offline on the CPU. Harmonica 1 needs no sample pack or neural network during playback.

- **Have a disk image?** Open it and [install the format your host supports](docs/playing.md#install-a-plugin). The Harmonica 1 disk image contains just the harmonica.
- **Starting from GitHub?** Check [Releases](https://github.com/gothicpixie/chimera-winds/releases) for a signed Harmonica 1 disk image. If none is listed, [build from source](#build-from-source). The didgeridoo is available as a source build.
- **Writing software?** The [Rust library](crates/chimera-winds/src/lib.rs) lets you render audio without a plugin host. Start with the [harmonica example](crates/chimera-winds/examples/harmonica.rs) or [didgeridoo demo](crates/chimera-winds/examples/demo.rs).

## Play your first phrase

Create a software instrument track. Load **Chimera Winds Harmonica 1** by gothicpixie in the instrument slot. Open the track’s plugin parameter panel to see the controls. The head on the cover is artwork. The plugin uses your music app’s interface.

To play along, drag the [harmonica MIDI file](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mid) onto that track, set the tempo to 120 BPM and press Play. To play the first two bars yourself, try these steps.

1. Leave D Harp off and Bend Range at 2. Hold B4 (MIDI 71). Pull the pitch wheel all the way down to hear the note fall to A4. In a piano roll, draw a downward ramp in the pitch bend lane.
2. Release the key, center the wheel and play C5 (72). Listen for the change of attack as the breath reverses.
3. Play C4, E4 and G4 (60, 64, 67) together. Release only E4. The tongue covers the middle hole while the outer reeds keep sounding.

For didgeridoo, load **Chimera Winds Didgeridoo** on a separate track. Hold D2 (38) for two bars. Turn Rhythm off to hear a steady drone, then move the Mouth control to sweep from "oo" to "ee".

The [playing guide](docs/playing.md) walks through both MIDI files, the ten holes, controller assignments and fixes for silent tracks. See [Harmonica 1 internals](docs/harmonica-v1.md) for measurements. [Harmonica Lab](docs/harmonica.md) is a separate experimental plugin for older projects.

## Build from source

Install Git, Make, CMake, Python 3 and the Xcode command line tools on an Apple silicon Mac. Use Rust 1.94.1 or a compatible stable release. The first build downloads public dependencies. The [airway engine](vendor/chimera/README.md) is included.

```sh
git clone https://github.com/gothicpixie/chimera-winds.git
cd chimera-winds
cargo fetch --locked
crates/chimera-winds-plugin/macos/build.sh --harmonica-v1
crates/chimera-winds-plugin/macos/build.sh
```

The last two commands build Harmonica 1 and Didgeridoo respectively. Each creates three locally signed bundles in `target/bundled`. [Copy one format per instrument](docs/playing.md#install-a-plugin) into your host's plugin folder. The `--harmonica` flag builds Harmonica Lab, so keep the `-v1` suffix for the release instrument.

### Render a WAV without a music app

From the repository root, run either command. Each example writes a mono WAV in the current directory. Choose a new output name to keep an earlier take.

```sh
cargo run --locked --release -p chimera-winds --example harmonica -- harmonica.wav
cargo run --locked --release -p chimera-winds --example demo -- didgeridoo.wav
```

The second example lasts 26 seconds. Listen for the tongue moving in the first five seconds and the player singing into the tube at 19 seconds. To change the harmonica part, [write a phrase in tab](docs/harmonica.md#write-a-phrase).

Run `make verify` to test both instruments and the Lab build. See [Contributing](CONTRIBUTING.md) for the checks to include with a change.

## Credits and license

Chimera Winds is an independent project. Jameson Hodge wrote [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth). Its authors have no affiliation with this project and do not endorse it.

The Winds code uses the [MIT license](LICENSE). The [engine notice](vendor/chimera/LICENSE) and [source credits](NOTICE.md) travel with the source. Plugin bundles include their dependency notices.
