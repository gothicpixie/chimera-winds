# Chimera Winds releases

## Harmonica 1.0.0

Chimera Winds Harmonica 1 is a ten-hole harmonica you play on an instrument track in your music software. Use a MIDI keyboard or draw notes in the piano roll. The plugin models the air moving through the player and the reeds, so a single breath can carry a slide or sound several holes together.

[Hear a four-bar example](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mp3) · [Follow the notes and controls](https://github.com/gothicpixie/chimera-winds/blob/main/docs/playing.md#four-bars-of-harmonica)

### Choose a download

- To play, download the file ending in `arm64.dmg`. It contains Harmonica 1 in AUv2, VST3 and CLAP formats for native Apple silicon hosts.
- To try two performances, download the examples ZIP. It contains MIDI parts and matching WAV files.
- To change the instrument or build the didgeridoo, download the source ZIP. Both instruments use the included Rust library.

### Install on an Apple silicon Mac

Open the signed and notarized `Chimera-Winds-Harmonica-1.0.0-arm64.dmg`. In Finder, press Shift-Command-G and enter the folder for your host. Copy the entire plugin bundle there.

| Format | Folder |
| --- | --- |
| AUv2 (.component) | `~/Library/Audio/Plug-Ins/Components/` |
| VST3 | `~/Library/Audio/Plug-Ins/VST3/` |
| CLAP | `~/Library/Audio/Plug-Ins/CLAP/` |

Restart your host, rescan instruments and load **Chimera Winds Harmonica 1** by gothicpixie. Use your host's parameter panel. Keep Harmonica Lab installed for older sessions. The new instrument has its own plugin IDs.

### Play a first note

Start with the default C harmonica. Draw B4 (MIDI 71) on the instrument track and press Play. Pull the pitch wheel down or draw a ramp to the bottom of the pitch bend lane. You should hear the note fall to A4. Return the wheel to center before playing C5 (72) to hear the breath reverse.

Hold C4, E4 and G4 (60, 64 and 67) together. Release just E4 to hear the outer two reeds keep sounding. A chord needs compatible reeds on the same breath. The last key you press leads.

### Play the examples

Drag either MIDI file onto the Harmonica 1 track. Keep the pitch bend and controller data when importing. Set the tempo to 120 BPM, leave D Harp off, turn on Bend Posture and set Bend Range to 3. Listen for the draw bend in *Low Tide* and the run back into a chord in *Switchback*.

Try the mod wheel to cup the hands. Set Amp to zero for the dry instrument. To play the same fingerings two semitones higher, let the sound fade for just over a second and switch on D Harp.

### Build from source

Follow the [build instructions](https://github.com/gothicpixie/chimera-winds#build-from-source). The source archive includes the modified [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth) airway engine and its MIT notice. Harmonica 1 calculates the sound on the CPU using the physical model and fixed calibration tables. It runs offline without neural inference or a sample library.

### Known limits

The upper register can sound bright. If you hear dropouts under heavy CPU load, increase the audio buffer. Apple's Audio Unit validator passed with a warning about preset names when restoring state.
