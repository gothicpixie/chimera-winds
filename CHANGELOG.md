# Chimera Winds releases

## Harmonica 1.0.0

Hold B4 (MIDI 71) and pull the pitch wheel down to A4. Center the wheel and play C5 to hear the breath reverse.

Twenty reeds share one airway. Hold C4, E4 and G4, then release E4 to hear the two outer holes with the middle one covered. For a slide, leave up to 32 ms between notes with Connected on. Leave a longer gap for a fresh attack.

### Install on an Apple silicon Mac

Open the signed and notarized `Chimera-Winds-Harmonica-1.0.0-arm64.dmg`. In Finder, press Shift-Command-G and enter the folder for your host. Copy the entire plugin bundle there.

| Format | Folder |
| --- | --- |
| AUv2 (.component) | `~/Library/Audio/Plug-Ins/Components/` |
| VST3 | `~/Library/Audio/Plug-Ins/VST3/` |
| CLAP | `~/Library/Audio/Plug-Ins/CLAP/` |

Restart your host, rescan instruments and load **Chimera Winds Harmonica 1** by gothicpixie. Use your host's parameter panel. Keep Harmonica Lab installed for older sessions. The new instrument has its own plugin IDs.

### Play the examples

The examples ZIP pairs MIDI files with WAV renders. Set the tempo to 120 BPM, leave D Harp off, turn on Bend Posture and set Bend Range to 3. Listen for the draw bend in *Low Tide* and the run back into a chord in *Switchback*.

Try the mod wheel to cup the hands. Set Amp to zero for the dry instrument. To play the same fingerings two semitones higher, let the sound fade for just over a second and switch on D Harp.

### Build from source

The source archive includes the modified [CHIMERA](https://github.com/jamesondh/chimera-vocal-synth) airway engine and its MIT notice. Start with the README. Harmonica 1 calculates the sound on the CPU using the physical model and fixed calibration tables. It runs offline without neural inference or a sample library.

### Known limits

The upper register can sound bright. If you hear dropouts under heavy CPU load, increase the audio buffer. Apple's Audio Unit validator passed with a warning about preset names when restoring state.
