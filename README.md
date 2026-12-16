# Chimera Winds

Jameson Hodge built [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth) to synthesize a human voice. We gave the singer a harmonica.

[Hear the first four bars](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mp3) · [Download Harmonica 1 for Apple silicon](https://github.com/gothicpixie/chimera-winds/releases/tag/harmonica-v1.0.0) · [Install and play](docs/playing.md)

![A wireframe CHIMERA head cups a harmonica in both hands.](docs/art/chimera-winds.jpg)

Chimera Winds lets you play a ten-hole harmonica or a didgeridoo from a MIDI keyboard or piano roll. You play the notes. CHIMERA supplies the lungs.

## What makes Chimera Winds different?

Both instruments start with the same open-source singing voice. We [extended CHIMERA at the lips](vendor/chimera/README.md) so the instrument and the singer share one airway. The player's breath sets the reeds in motion, and pressure from the instrument pushes back into the mouth.

You can hear what that means on a keyboard. Hold C4, E4 and G4 on the harmonica, then lift your middle finger. The player blocks one hole with the tongue and keeps blowing through the other two. Switch to didgeridoo and the same tongue can shape a vowel while the lips keep buzzing.

You can follow both instruments back to the same function in the Rust code. The [harmonica](crates/chimera-winds/src/harmonica.rs#L541-L543) connects ten pairs of reeds to the singer. The [didgeridoo](crates/chimera-winds/src/didgeridoo.rs#L535-L537) connects a tube. The singer even keeps the vocal folds. The [didgeridoo score](crates/chimera-winds/examples/demo.rs#L49) switches them on at 19 seconds.

## What happens at the lips?

Say "oo" and slowly change it to "ee". Feel how far your tongue moves. CHIMERA models how that movement changes the shape of your airway and which frequencies ring out.

[Watch both examples at full speed with sound](https://github.com/gothicpixie/chimera-winds/blob/main/docs/examples/airway.mp4) or follow the slow motion below. The bars show levels measured from the recordings.

The cutaway shows the first three holes of the harmonica from above. [Listen at three seconds](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mp3). E drops out while C and G keep ringing. Now try C4 and D4 together. You'll only hear one. They share the first hole, and playing both would mean breathing in and out at the same time.

![The tongue blocks the middle hole. The level of E drops while C and G continue.](docs/art/tongue-block.gif)

[Listen to the didgeridoo](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/singing-drone.mp3). The side view traces the tongue and palate directly from CHIMERA’s simulation. In the first five seconds the player mouths "oo, ee, oo" twice. The drone stays on D. Watch how the gap between the tongue and the roof of the mouth narrows toward the front.

![As the mouth moves from oo to ee and back, the harmonics change over a steady D2.](docs/art/vowel-sweep.gif)

## Play along

These four-bar examples use the default plugin settings at 120 BPM. Listen to the MP3 or download the MIDI file to try the same part in your own session.

| Instrument | What to listen for | Files |
| --- | --- | --- |
| Ten-hole harmonica in C | A bend down to A, a chord that loses its middle note at 3 s, then a slide and a change in tone as the hands close | [Audio](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mp3) · [MIDI](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mid) |
| Didgeridoo | A pulsing D drone slides up to A and back. At five seconds the lips tighten for a short high toot. | [Audio](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/didgeridoo.mp3) · [MIDI](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/didgeridoo.mid) |

## Get the instruments

The plugins run inside a music app that hosts AUv2, VST3 or CLAP instruments. They take MIDI in and produce audio. You can draw every note and controller change with a mouse. You don't need a microphone, a breath controller or a separate CHIMERA installation. Both instruments run offline on the CPU. Harmonica 1 needs no sample pack or neural network during playback.

- **Harmonica 1** for Apple silicon Macs comes in a [signed disk image](https://github.com/gothicpixie/chimera-winds/releases/download/harmonica-v1.0.0/Chimera-Winds-Harmonica-1.0.0-arm64.dmg). Open it and [install the format your host supports](docs/playing.md#install-a-plugin).
- **Didgeridoo** is available as a [source build](#build-from-source).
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
