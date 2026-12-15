# Harmonica Lab in C

For the standalone release, see [Harmonica 1](harmonica-v1.md).

## Play in a DAW

For independent reeds, set Reed Independence and Phrasing to 1 with Connected on and Reed Response at Original. Reed Independence defaults to zero.

For the phrasing experiment, turn on Connected and raise Phrasing to 1. At zero the earlier Connected timing is preserved.

Load **Chimera Winds Harmonica Lab** by gothicpixie on an instrument track. Hold MIDI note 71 (B4) and pull the pitch wheel all the way down to hear it bend to A4. Center the wheel and play 72 (C5) to hear the player switch from drawing air to blowing.

**Connected** starts on in this lab build. Hold C4, add E4, then add G4. You should hear three blow reeds sharing the same breath. Release E4 to hear the two outer holes with the middle covered. Hold C4 and C5 to cover holes 2 and 3 with the tongue.

The newest key leads. Other held keys can sound with it if they use the same breath direction, fit within five holes and leave at most one continuous tongue block. The plugin favors recent keys when a grip is impossible. G4 uses 3 blow after a blow note and 2 draw otherwise. Only the lead bends. A held bent note drops out when another key leads. Picking a note on the opposite plate reverses airflow.

With Spread at zero, play a line with short gaps to move the lips across the comb. The player keeps air moving for up to 32 ms after key release. A longer gap gives the next note a fresh attack. This also extends the end of a detached note by 32 ms. With several compatible keys down, their positions take precedence over Spread. Switch Connected off to restore last-key priority and immediate release.

Reed Response controls the separate experiment in tone. Set it to Original to hear only the fingering changes. The MIDI performance uses approximate travel times. The model does not infer the player's intended tongue or breath from MIDI.

- **Cup** or the mod wheel closes the hands around the harmonica. **Mouth** or CC 74 moves the tongue from “oo” to “ee”.
- **Spread** adds a neighboring hole at 0.5 and a third at 1. Only the lead bends.
- Velocity starts the breath. CC 2 and CC 11 scale it, aftertouch adds pressure, and CC 64 holds it after key release.

The plugin uses the standard airway model. Use the tab player for tongue-blocked octaves. The experimental tongue surface requires the research build.

### Build and check on Apple silicon

Run these commands from the repository root. The harmonica has separate plugin IDs and installs alongside the didgeridoo. Rescan instruments in your DAW if it was open during installation.

```sh
crates/chimera-winds-plugin/macos/build.sh --harmonica --install
crates/chimera-winds-plugin/macos/validate.sh --harmonica harp.wav
```

## Listen

Run from the repository root. Each command needs a new output path. The example writes a dry 48 kHz mono float WAV.

```sh
cargo run --release -p chimera-winds --example harmonica -- blues.wav
cargo run --release -p chimera-winds --example harmonica -- straight.wav scale
cargo run --release -p chimera-winds --example harmonica -- shapes.wav crates/chimera-winds/examples/harmonica.tab
```

The first phrase starts on 2 draw. Listen for the lift from C♯ to D on 4 draw and the change to short chords at 5.1 seconds. The scale alternates blow and draw on each hole, without vibrato.

## Write a phrase

Save these rows as `reply.tab`. Time and length are in seconds. A positive hole means blow, a negative hole means draw. Both bend values are semitones down from the straight note. Breath and spread run from 0 to 1.

```text
# start  length  hole  initial-bend  final-bend  breath  spread
0.00     0.90    -4    1.0           0.0         0.84    0.04
1.04     0.18    +4    0.0           0.0         0.70    0.12
1.36     0.50    -3    1.0           2.0         0.80    0.00
1.92     1.20    -2    0.0           0.2         0.80    0.04
```

```sh
cargo run --release -p chimera-winds --example harmonica -- reply.wav reply.tab
```

Write the notes in time order without overlap. Gaps release the breath. For a chord, use spread. The example adds a short tongue attack, moves the hands and adds vibrato. It updates the gesture every 2 ms. For exact control over those choices, use the library directly.

## Tongue blocks, split intervals and lip shapes

[The shapes study](../crates/chimera-winds/examples/harmonica.tab) begins with a D on hole 4. At 1.21 seconds hole 1 joins an octave below it. At 2.36 the tongue lifts to uncover the two middle reeds, then seals them again. At 5.95 listen to the change in a sustained G as the lips round and the tongue rises. At 12.84 the player holds five holes in one breath while changing how many holes the tip covers.

Add any of the following after the seven standard columns. The examples use `~` for a smooth change over a note. A single value holds the control steady. All controls other than hole numbers and `join` range from 0 to 1.

| Tab entry | What the player does |
| --- | --- |
| `holes=1-4` | Put the lips over one to five consecutive holes. Keep the spread column at 0. The signed lead hole still determines the breath direction and gets any bend. |
| `block=2-3` | Within that span, place the tongue over one contiguous group, leaving the lead exposed. |
| `seal=0~1` | Press the tongue onto those holes. At 0 they are open, at 1 contact is complete. |
| `width=0~1` | Widen the contact from a single hole pitch centered on the block to the whole block. The edges can partly uncover a hole. |
| `open=.4~.8 round=.9~.1` | Open the lips and move from puckered to spread. |
| `tongue=.1~.8` | Move the tongue body from “oo” through “ah” toward “ee” while keeping the tip in place. |
| `curl=.4 hollow=.1` | Curl the blade and depress the middle of the tongue. |
| `join` | Continue the preceding breath, including its vibrato. The rows must touch and use the same breath direction. |

A block defaults to full seal and full width. Both controls require a block. Lip opening and rounding default to 0.5. The examples use the original automatic vowel movement unless a tongue target is given.

CHIMERA calculates a side view of the vocal tract. Winds adds a contact area across the comb. It estimates the open fraction of each reed slot from overlap with the tongue. The resulting reeds share pressure and the same air path. This approximation leaves the underlying speech engine unchanged.

## Play from Rust

Construct `chimera_winds::harmonica::Player` off the audio thread. The library example in [harmonica.rs](../crates/chimera-winds/src/harmonica.rs) shows a bent note. Call `play` to move to a fingering, then `set_bend` to move the pitch within that note. A new `play` takes the bend from the new fingering. `Fingering::from_midi` favors straight notes and chooses 2 draw for G4. It returns `None` for unreachable pitches.

| Hole | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Blow | C4 | E4 | G4 | C5 | E5 | G5 | C6 | E6 | G6 | C7 |
| Draw | D4 | G4 | B4 | D5 | F5 | A5 | B5 | D6 | F6 | A6 |
| Blow bend limit | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 2 |
| Draw bend limit | 1 | 2 | 3 | 1 | 0 | 1 | 0 | 0 | 0 | 0 |

- `set_breath` opens the breath from 0 to 1. Set it to zero and keep rendering for the release. `set_pressure` sets the full pressure in cm H₂O, from 0 to 16. `flow` is negative when drawing.
- `set_spread` opens the neighboring hole, then a third hole above 0.5. Holes 9 and 10 spread downward. Only the selected hole bends.
- `set_cup` moves the hands from open to cupped. `set_mouth` moves the tongue from “oo” through “ah” to “ee”. Both controls take values from 0 to 1.

Use `play_chord` for the split octave. A subsequent `play` or `set_spread` restores simple playing. `set_tongue_width` can change contact during the held note. `set_lips` controls opening and rounding. `set_blade` controls curl and hollowing.

```rust
use chimera_winds::harmonica::{Direction, Embouchure, Fingering, Player};
use chimera::anatomy::human::BodyMix;
let mut harp = Player::new(48_000., BodyMix::MALE);
let lead = Fingering::new(4, Direction::Draw).unwrap();
let octave = Embouchure::new(1, 4).unwrap().block(2, 3).unwrap();
harp.play_chord(lead, octave, 1.).unwrap();
harp.set_breath(0.82);
harp.render(&mut [0.; 4800]);
```

## What is modeled

CHIMERA's airway drives the comb, a shared port for the moving reed slots, the covers and the opening between the hands. The pressure drop controls reed excursion. Changes in the aperture and the volume of air displaced by the reeds both affect the radiated sound. No recordings are mixed in.

The paired motion during bends follows the observations of [Bahnson, Antaki and Beery](https://pubmed.ncbi.nlm.nih.gov/9566334/). This model prescribes the coupled frequency and shifts motion between the two reeds as the bend deepens. The player supplies bend depth. The tongue changes the resonance of the airway. The model does not infer bend depth from tongue position. For six gaps in the scale, `Fingering::overbend` lets the opposite reed plate sound.

Run `cargo test -p chimera-winds` for the fingering, pitch, flow reversal, release, tone control, allocation and buffer-size checks.
