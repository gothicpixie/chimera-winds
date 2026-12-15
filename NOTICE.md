# Source credits

Chimera Winds uses the [CHIMERA voice engine](https://github.com/jamesondh/chimera-vocal-synth) by Jameson Hodge. The [engine directory](vendor/chimera/README.md) records the two changes at the lips and retains the original license.

The plugin uses [nih-plug](https://github.com/robbert-vdh/nih-plug), [clap-sys](https://github.com/micahrj/clap-sys) and [clap-wrapper](https://crates.io/crates/clap-wrapper). Each macOS bundle carries LICENSE and THIRD-PARTY-LICENSES.txt in Contents/Resources.

## Harmonica calibration

The release contains numeric control tables. The experimental Lab build uses fitted weights. The recordings below served as measurement sources and are absent from the plugins and source archive.

- Reed response used Hohner Special 20 notes from the [Versilian Community Sample Library](https://github.com/sgossner/VCSL) (CC0).
- Transition timing used three CC0 Freesound recordings, [Hohner Harp by SeryLis](https://freesound.org/s/196565/), [Harmonica_Riff by georgisound](https://freesound.org/s/369292/) and [Harmonica Jammin by Vibratair](https://freesound.org/s/403113/).
- Low draw attacks used pitch and level measurements from [harmonica-timbre-analysis](https://github.com/cabralgabriel/harmonica-timbre-analysis/tree/17c4fb3815d0221825d909e4ad00454db5a2b0f2). We found no explicit license for those recordings at that revision.
- The bend posture and hand closure fits used measurements from simulations.

The Winds MIT license covers the project's code. It grants no rights to third-party recordings. The cover is an AI-assisted illustration based on the project's wireframe performance visualization.
