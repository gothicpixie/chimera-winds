# Playing Chimera Winds

Chimera Winds is a pair of software instruments. Your recording app (also called a DAW or host) sends MIDI notes and controller movements to a plugin. The plugin turns them into sound. You can play live, edit the part in a piano roll or import a MIDI file. Recording the track's audio gives you a performance you can share with someone who doesn't have the plugin.

[Harmonica walkthrough](#four-bars-of-harmonica) · [Didgeridoo walkthrough](#four-bars-of-didgeridoo) · [Troubleshooting](#troubleshooting)

## Install a plugin

Use a native Apple silicon host on a Mac. The Harmonica 1 disk image contains three formats of the same instrument. If you [built from source](../README.md#build-from-source), look in `target/bundled` instead. A didgeridoo build produces bundles named `ChimeraWinds` with the same extensions.

1. Quit your host. Choose one format it supports. For example, use the Audio Unit for Logic Pro or GarageBand.
2. In Finder, press Shift-Command-G, paste the corresponding path below and press Return. If the last folder is missing, create it inside `~/Library/Audio/Plug-Ins/`.
3. Copy the entire bundle into that folder. Eject the disk image if you used one.
4. Reopen the host. If it hasn't found the instrument, rescan plugins in its settings.

| Format | Harmonica bundle | Folder |
| --- | --- | --- |
| Audio Unit (AUv2) | `ChimeraWindsHarmonicaV1.component` | `~/Library/Audio/Plug-Ins/Components/` |
| VST3 | `ChimeraWindsHarmonicaV1.vst3` | `~/Library/Audio/Plug-Ins/VST3/` |
| CLAP | `ChimeraWindsHarmonicaV1.clap` | `~/Library/Audio/Plug-Ins/CLAP/` |

Leave Harmonica Lab installed if you have projects that use it. Lab and Harmonica 1 appear as different instruments. To uninstall one, quit the host and remove just its bundles.

## Make a sound

Create a software instrument track. In its instrument slot, look under **gothicpixie** for Chimera Winds Harmonica 1 or Chimera Winds Didgeridoo. Choose the instrument slot even if the track also has audio effects. Use the host's own parameter panel to adjust the instrument. The plugins have no separate graphical editor.

For live playing, select the track, route your keyboard to it and enable monitoring or record arm as your host requires. Without a keyboard, create a MIDI clip, draw a note and press Play. Try middle C (MIDI 60) on harmonica or D2 (MIDI 38) on didgeridoo. Octave labels differ across apps, so use the MIDI numbers if in doubt.

To follow the examples, start with a fresh instance, set 4/4 at 120 BPM and drag the corresponding MIDI file onto the instrument track at bar 1. Keep the controller data when importing. If your host creates a new track, move the clip onto the track with the plugin. Each clip lasts eight seconds. The audio files include an extra second for the sound to fade.

## Four bars of harmonica

[Hear the plugin](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mp3) · [Download the MIDI](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/harmonica.mid)

Use the defaults for this clip. D Harp and Bend Posture are off, Connected is on and Bend Range is 2 semitones.

| Time | Play or draw | Listen for |
| --- | --- | --- |
| 0–2 s | Hold B4 (71). From 0.5 to 0.9 s, take pitch bend from center to minimum. Release B4, reset bend to center and play C5 (72) at 1.5 s. | B falls to A on the same reed pair. The player switches from drawing air to blowing for C. |
| 2–4 s | Start C4, E4 and G4 (60, 64, 67) together. End E4 at 3 s. Keep the other two until 3.8 s. | The middle reed drops out while the outer two keep sounding. |
| 4–6 s | Play C5, E5 and G5 (72, 76, 79) at 4, 4.5 and 5 s. Leave 20 ms between notes. | The mouth travels across the holes on one breath. Shorten each note by another 100 ms to hear separate attacks. |
| 6–8 s | Hold D5 (74). Draw a rise and fall in the mod wheel lane (CC 1), from 0 to 120 and back to 0. | The hands close around the harmonica and open again. The tone changes while the pitch stays nearly steady. |

### Why some chords work and others don't

Each hole has a blow reed and a draw reed. The most recent note leads. Other held notes can join it if they use the same breath direction, span at most five holes and leave at most one continuous gap for the tongue to cover. Only the lead bends. Try C4 and D4 together. They use opposite breaths through the same hole, so you hear one at a time.

These are the straight notes on the C harmonica. The plugin also maps notes between them to bends or overbends. Use MIDI 60–96. A pitch outside the playable range can leave the previous note sounding.

| Hole | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Blow | C4 | E4 | G4 | C5 | E5 | G5 | C6 | E6 | G6 | C7 |
| Draw | D4 | G4 | B4 | D5 | F5 | A5 | B5 | D6 | F6 | A6 |

For a D harmonica, turn on D Harp before playing. The same MIDI notes sound two semitones higher. To switch mid-session, release the keys and sustain pedal and wait just over one second before playing again.

### Shape the performance

| Goal | Control |
| --- | --- |
| Change the attack or swell a held note | Velocity sets the initial breath. Draw CC 2 for breath or CC 11 for expression. Channel pressure adds force. |
| Join two notes | Leave Connected on and use a gap of up to 32 ms between compatible notes. A longer gap starts a fresh attack. Turn Connected off for single-note playing with last-key priority. |
| Add neighboring reeds to one note | Raise Spread toward 0.5 for a second hole or 1 for a third. Held chords take priority. |
| Change the color | Use Cup or CC 1 for the hands and Mouth or CC 74 for tongue position. Set Amp to zero to hear the dry model. |
| Make a deeper bend | Turn on Bend Posture and try Bend Range 3 on B4. Bend Feel shapes the start of low draw bends. Each reed pair has its own limit. |
| Hold after key release | Press the sustain pedal (CC 64). Release it before a clean break. |

The separate *Low Tide* and *Switchback* release examples use Bend Posture on and Bend Range 3. Those settings differ from the four-bar exercise above.

## Four bars of didgeridoo

[Hear the plugin](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/didgeridoo.mp3) · [Download the MIDI](https://raw.githubusercontent.com/gothicpixie/chimera-winds/main/docs/examples/didgeridoo.mid)

Start with Rhythm on. This is a monophonic instrument. One key sets the length of the simulated tube, and a second key moves the pitch of the same drone.

1. Hold D2 (38) from the beginning until 7.2 s. The tongue and breath supply the pulse.
2. While holding D, add A2 (45) at 2 s and release it at 3.5 s. Listen for the slide up to A and back. Adjust Glide to change its speed.
3. At 5 s, push the mod wheel all the way up for half a second. The lips tighten and produce a higher note called a toot.
4. Play the clip again with Rhythm off. Use CC 74 to move the tongue yourself. Switch back to the harmonica and the mod wheel closes the hands instead.

## Didgeridoo controls

| Play | What it does |
| --- | --- |
| A key | The note sets the length of the tube. How hard you strike the key sets the breath pressure. Notes outside A1–F♯3 move by octaves into that range. Each new phrase starts on the first beat of the rhythm. |
| A second key while the first is held | Slides to it on the same breath at the Glide speed. Release the second key to slide back. |
| Sustain pedal (CC 64) | Keeps blowing after the keys are up. |
| Breath controller (CC 2), expression (CC 11) | Scale the breath. At zero the drone stops. |
| Aftertouch | Blows up to 40% harder. |
| Mod wheel (CC 1) | Past halfway, the lips tighten into the toot. |
| CC 74 | Moves the tongue from "oo" to "ee". |
| Pitch wheel | Bends the pitch up or down by two semitones at the default Bend Range. |

Rhythm starts on. It controls the tongue and breath while you play. With Sync on, the pattern follows the host tempo. Otherwise the Tempo knob sets the speed from 60 to 200 BPM. The mod wheel still triggers a toot during the pattern.

Turn Rhythm off to hold a steady drone. Move the tongue with Mouth or CC 74. The last change wins. Toot and the mod wheel work the same way. Breath sets lung pressure at full breath from 8 to 20 cmH₂O.

To render a held note from the repository root, run the following command.

```sh
cargo run --release -p chimera-winds-plugin --example hold -- hold.f32   # one key held, 16 s, raw floats at 48 kHz
```

The bore simulation stops about two seconds after the last note and wakes on the next key press.

## Troubleshooting

| Symptom | Try this |
| --- | --- |
| The instrument is missing | Check the bundle extension against the folder, restart the native Apple silicon host and rescan its instruments. A source ZIP needs a build first. |
| The meter stays still | Confirm the MIDI clip is on the instrument track. Send CC 2 and CC 11 at 127, release sustain and play MIDI 72 on the C harp or 38 on didgeridoo. |
| The harp is a whole tone high | Turn off D Harp, release the keys and wait for the sound to fade. |
| The bend is missing or the next note is flat | Check the pitch bend lane. It should move below center, then return to center before the next attack. The mod wheel controls tone. |
| Playback crackles | Increase the host's audio buffer and close other CPU-heavy tasks. |
| Both channels sound identical | Each instrument produces one signal. A stereo track gets the same signal on both channels. |
