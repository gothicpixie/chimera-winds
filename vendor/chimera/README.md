# CHIMERA airway engine

This directory contains the Rust library from [Jameson Hodge's CHIMERA](https://github.com/jamesondh/chimera-vocal-synth) with two changes from the Winds fork. Commit `6ff7047` adds a load at the lips through `HumanAirway::with_lip_load`. Commit `3ae7519` lets the load supply turbulence.

The files in `src` match `crates/chimera/src` at fork revision `3ae7519e33d24d14c41cd76de218fe9652b1e3ad`. The upstream base was `bd269c5`. The standalone Cargo manifest spells out the inherited package fields and omits the test dependency. This copy excludes the upstream apps, examples and integration tests.

Keep the original [MIT notice](LICENSE) with the library. When updating, compare the source tree, record the new revision here and run the Winds tests.
