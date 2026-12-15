//! Wind instruments a CHIMERA head plays. The player is the engine's human voice, lungs to lips;
//! the instrument is built onto its airway at the lips (`HumanVoice::with_lip_load`), so the
//! sound is the instrument's, shaped by everything behind the lips: the breath, the tongue's
//! position, and the folds if the player sings into it.
//!
//! Like the engine: no allocation while rendering, all transcendental math through
//! `chimera::math`, and output independent of the caller's block size.

pub mod didgeridoo;
pub mod harmonica;
pub mod rhythm;
