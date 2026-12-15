//! The didgeridoo or harmonica as an audio plugin: a CHIMERA head plays it from MIDI. nih-plug makes it a CLAP
//! plugin and `clap-wrapper` adds VST3 and AUv2 to the same binary. It has no editor: the host
//! shows its parameters. See `core.rs` for what the keys and controllers do.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use nih_plug::prelude::*;

pub mod core;

use self::core::{Event, MIN_SAMPLE_RATE, Settings};
#[cfg(feature = "harmonica")]
pub mod harp;
#[cfg(feature = "harmonica")]
#[cfg(not(feature = "harmonica-v1"))]
mod reed;
#[cfg(feature = "harmonica-v1")]
mod production;
#[cfg(feature = "harmonica-v1")]
use production as reed;
#[cfg(feature = "harmonica")]
use harp::HarpParams as ActiveParams;
#[cfg(all(feature = "harmonica", not(feature = "harmonica-v1")))]
use harp::Harp as ActiveCore;
#[cfg(feature = "harmonica-v1")]
use harp::Tuned as ActiveCore;
#[cfg(not(feature = "harmonica"))]
use self::{core::Core as ActiveCore, DidgeridooParams as ActiveParams};

/// The host parameters. Their IDs are permanent once released: saved projects refer to them.
#[derive(Params)]
pub struct DidgeridooParams {
    #[id = "gain"]
    pub gain: FloatParam,
    /// lung pressure at full breath (cmH₂O)
    #[id = "breath"]
    pub breath: FloatParam,
    /// the tongue, "oo" to "ee"
    #[id = "mouth"]
    pub mouth: FloatParam,
    #[id = "toot"]
    pub toot: BoolParam,
    /// a slide between held notes (s)
    #[id = "glide"]
    pub glide: FloatParam,
    /// the pitch wheel's range each way (semitones)
    #[id = "bend_range"]
    pub bend_range: FloatParam,
    /// play a held key in beats, as a player does
    #[id = "rhythm"]
    pub rhythm: BoolParam,
    /// the rhythm's tempo when it isn't following the host's
    #[id = "tempo"]
    pub tempo: FloatParam,
    /// follow the host's tempo
    #[id = "sync"]
    pub sync: BoolParam,
}

/// The slowest and fastest the rhythm plays (quarter notes a minute).
const TEMPO_RANGE: (f32, f32) = (60.0, 200.0);

/// The vowels the Mouth parameter moves the tongue through, as it names them.
const VOWELS: [&str; 5] = ["oo", "oh", "ah", "eh", "ee"];

/// The vowel the tongue is nearest at a Mouth value.
fn vowel(x: f32) -> &'static str {
    VOWELS[((x.clamp(0.0, 1.0) * 4.0).round() as usize).min(4)]
}

/// A Mouth value typed in: a vowel, or a percentage ("50", "50%", "50% (ah)").
fn mouth_from(text: &str) -> Option<f32> {
    let t = text.trim();
    if let Some(i) = VOWELS.iter().position(|v| t.eq_ignore_ascii_case(v)) {
        return Some(i as f32 / 4.0);
    }
    let number = t.split(|c: char| !(c.is_ascii_digit() || c == '.')).next()?;
    number.parse::<f32>().ok().map(|v| (v / 100.0).clamp(0.0, 1.0))
}

impl Default for DidgeridooParams {
    fn default() -> Self {
        let s = Settings::default();
        Self {
            gain: FloatParam::new("Gain", 0.0, FloatRange::Linear { min: -30.0, max: 12.0 }).with_smoother(SmoothingStyle::Linear(20.0)).with_step_size(0.1).with_unit(" dB"),
            breath: FloatParam::new("Breath", s.breath, FloatRange::Linear { min: 8.0, max: 20.0 }).with_step_size(0.1).with_unit(" cmH2O"),
            mouth: FloatParam::new("Mouth", s.mouth, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_value_to_string(Arc::new(|v| format!("{:.0}% ({})", v * 100.0, vowel(v))))
                .with_string_to_value(Arc::new(mouth_from)),
            toot: BoolParam::new("Toot", s.toot),
            glide: FloatParam::new("Glide", s.glide, FloatRange::Skewed { min: 0.005, max: 1.0, factor: FloatRange::skew_factor(-2.0) })
                .with_unit(" ms")
                .with_value_to_string(Arc::new(|v| format!("{:.0}", v * 1000.0)))
                .with_string_to_value(Arc::new(|t| t.trim().trim_end_matches("ms").trim().parse::<f32>().ok().map(|v| v / 1000.0))),
            bend_range: FloatParam::new("Bend Range", s.bend_range, FloatRange::Linear { min: 0.0, max: 12.0 }).with_step_size(1.0).with_unit(" st"),
            rhythm: BoolParam::new("Rhythm", s.rhythm),
            tempo: FloatParam::new("Tempo", s.tempo, FloatRange::Linear { min: TEMPO_RANGE.0, max: TEMPO_RANGE.1 }).with_step_size(1.0).with_unit(" bpm"),
            sync: BoolParam::new("Sync", true),
        }
    }
}

impl DidgeridooParams {
    /// The parameters' values now. The rhythm follows the host's tempo when Sync is on and the
    /// host gives one, within the Tempo parameter's range.
    pub fn settings(&self, host_tempo: Option<f64>) -> Settings {
        let tempo = match host_tempo {
            Some(bpm) if self.sync.value() && bpm.is_finite() => (bpm as f32).clamp(TEMPO_RANGE.0, TEMPO_RANGE.1),
            _ => self.tempo.value(),
        };
        Settings { breath: self.breath.value(), mouth: self.mouth.value(), toot: self.toot.value(), glide: self.glide.value(), bend_range: self.bend_range.value(), rhythm: self.rhythm.value(), tempo }
    }
}

#[cfg(not(feature = "harmonica"))]
pub type Didgeridoo = Instrument;

pub struct Instrument {
    params: Arc<ActiveParams>,
    /// None until active, and below [`MIN_SAMPLE_RATE`]
    core: Option<Box<ActiveCore>>,
    /// set by a panic or a non-finite sample: silence until the host activates it again
    faulted: bool,
    mono: Vec<f32>,
}

impl Default for Instrument {
    fn default() -> Self {
        Self { params: Arc::new(ActiveParams::default()), core: None, faulted: false, mono: Vec::new() }
    }
}

/// A host note event as the core sees it. The instrument is mono, so every channel plays it.
fn core_event(ev: &NoteEvent<()>) -> Option<Event> {
    Some(match *ev {
        NoteEvent::NoteOn { note, velocity, .. } => Event::NoteOn { note, velocity },
        NoteEvent::NoteOff { note, .. } => Event::NoteOff { note },
        NoteEvent::Choke { .. } => Event::AllOff,
        NoteEvent::MidiPitchBend { value, .. } => Event::Bend(value),
        NoteEvent::MidiChannelPressure { pressure, .. } => Event::Pressure(pressure),
        NoteEvent::MidiCC { cc, value, .. } => Event::Control { cc, value },
        _ => return None,
    })
}

impl Plugin for Instrument {
    #[cfg(feature = "harmonica")]
    const NAME: &'static str = if cfg!(feature="harmonica-v1") {"Chimera Winds Harmonica 1"} else {"Chimera Winds Harmonica Lab"};
    #[cfg(not(feature = "harmonica"))]
    const NAME: &'static str = "Chimera Winds Didgeridoo";
    const VENDOR: &'static str = "gothicpixie";
    const URL: &'static str = "https://github.com/gothicpixie/chimera-winds";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = if cfg!(feature="harmonica-v1") {"1.0.0"} else {env!("CARGO_PKG_VERSION")};

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[
        AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(2), ..AudioIOLayout::const_default() },
        AudioIOLayout { main_input_channels: None, main_output_channels: NonZeroU32::new(1), ..AudioIOLayout::const_default() },
    ];
    const MIDI_INPUT: MidiConfig = MidiConfig::MidiCCs;
    const SAMPLE_ACCURATE_AUTOMATION: bool = false;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    // Runs where the host activates or restores, with `process` held off by nih-plug's plugin lock:
    // building the player allocates.
    fn initialize(&mut self, _layout: &AudioIOLayout, config: &BufferConfig, _context: &mut impl InitContext<Self>) -> bool {
        let fs = config.sample_rate as f64;
        // below this, silence rather than refusing to activate, which some hosts' scans treat as an error
        self.core = (fs >= MIN_SAMPLE_RATE).then(|| Box::new(ActiveCore::new(fs, &self.params.settings(None))));
        if self.core.is_none() {
            nih_error!("the instrument needs a sample rate of at least {MIN_SAMPLE_RATE} Hz; it stays silent");
        }
        self.faulted = false;
        self.mono = vec![0.0; config.max_buffer_size as usize];
        true
    }

    fn reset(&mut self) {
        if let Some(core) = self.core.as_mut() {
            core.reset();
        }
    }

    fn process(&mut self, buffer: &mut Buffer, _aux: &mut AuxiliaryBuffers, context: &mut impl ProcessContext<Self>) -> ProcessStatus {
        let n = buffer.samples();
        let out = buffer.as_slice();
        let params = self.params.clone();
        let tempo = context.transport().tempo;
        let (Some(core), false, true) = (self.core.as_mut(), self.faulted, n <= self.mono.len()) else {
            for ch in out.iter_mut() {
                ch.fill(0.0);
            }
            return ProcessStatus::KeepAlive;
        };
        let mono = &mut self.mono[..n];

        let ok = catch_unwind(AssertUnwindSafe(|| {
            core.apply(&params.settings(tempo));
            // split the block at each event, so notes start on their sample
            let mut at = 0;
            while let Some(ev) = context.next_event() {
                let t = (ev.timing() as usize).min(n);
                if t > at {
                    core.render(&mut mono[at..t]);
                    at = t;
                }
                if let Some(e) = core_event(&ev) {
                    core.event(e);
                }
            }
            if at < n {
                core.render(&mut mono[at..n]);
            }
        }));
        // a panic, or a non-finite sample (an unstable airway): silence rather than NaN in the
        // host's mix bus, until the host activates the plugin again
        if ok.is_err() || !mono.iter().all(|x| x.is_finite()) {
            self.faulted = true;
            for ch in out.iter_mut() {
                ch.fill(0.0);
            }
            return ProcessStatus::KeepAlive;
        }

        for x in mono.iter_mut() {
            *x *= util::db_to_gain_fast(params.gain.smoothed.next());
        }
        for ch in out.iter_mut() {
            ch.copy_from_slice(mono);
        }
        ProcessStatus::KeepAlive
    }
}

impl ClapPlugin for Instrument {
    #[cfg(feature = "harmonica")]
    const CLAP_ID: &'static str = if cfg!(feature="harmonica-v1") {"com.github.gothicpixie.chimera-winds.harmonica-v1"} else {"com.github.gothicpixie.chimera-winds.harmonica-lab"};
    #[cfg(feature = "harmonica")]
    const CLAP_DESCRIPTION: Option<&'static str> = Some("Ten-hole harmonica played by a physically modelled human airway");
    #[cfg(not(feature = "harmonica"))]
    const CLAP_ID: &'static str = "com.github.gothicpixie.chimera-winds.didgeridoo";
    #[cfg(not(feature = "harmonica"))]
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A didgeridoo played by a physically modelled human airway");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[ClapFeature::Instrument, ClapFeature::Synthesizer, ClapFeature::Mono, ClapFeature::Stereo];
}

nih_export_clap!(Instrument);
clap_wrapper::export_vst3!();
clap_wrapper::export_auv2!();

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mouth_reads_and_names_its_vowels() {
        let p = DidgeridooParams::default();
        assert_eq!(p.mouth.normalized_value_to_string(0.5, true), "50% (ah)");
        assert_eq!(p.mouth.normalized_value_to_string(1.0, true), "100% (ee)");
        for (text, value) in [("ee", 1.0), ("OO", 0.0), ("eh", 0.75), ("50% (ah)", 0.5), ("30", 0.3), ("30 %", 0.3), ("150", 1.0)] {
            assert_eq!(p.mouth.string_to_normalized_value(text), Some(value), "{text:?}");
        }
        assert_eq!(p.mouth.string_to_normalized_value("loud"), None);
    }
}
