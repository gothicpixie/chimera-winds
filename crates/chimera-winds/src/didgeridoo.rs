//! A didgeridoo the head plays. Its lips, pressed on the mouthpiece, open and shut once a cycle and
//! let the breath into a rigid bore that widens toward its far end. The player holds them just
//! above one of the bore's resonances: the first for the drone, the second for the "toot" above it.
//! The breath's pressure sets how wide they swing, so a harder breath is louder and brighter and
//! leaves the pitch alone.
//!
//! The mouth sits behind the lips, so the tongue's position moves whole bands of the drone as a
//! player's does, and the folds can sing into it. The throat is held narrow. The lips can also
//! be left to buzz by themselves ([`Embouchure::swing`] at 0): an outward-striking valve, the
//! engine's `LipReed` with the jet between the lips, which the bore's pressure drives. It is the
//! more literal model and the less like a recording
//! (`docs/investigation-didgeridoo-timbre.md`). The bore can glide in length (a slide
//! didgeridoo), which is how one instrument plays every drone in its range.

use chimera::airway::frequency::{find_peaks, linspace, transfer_function};
use chimera::airway::network::{AirwayNetwork, Area, NoiseSpec, PortSpec, Tube, TubeSpec};
use chimera::anatomy::human::{ArticKey, ArticPatch, BodyMix, NEUTRAL};
use chimera::math::{PI, clamp, exp, js_max, js_min, lerp, pow, sin};
use chimera::phonetics::inventory::phoneme;
use chimera::phonetics::planner::vowel_artic;
use chimera::physics::{C_SOUND, RHO};
use chimera::voice::human_airway::LipLoad;
use chimera::voice::human_voice::{HumanVoice, SourcePatch, oversample_for};
use std::any::Any;

/// A didgeridoo's bore: a rigid tube that widens from the mouthpiece to its far end.
#[derive(Clone, Copy, Debug)]
pub struct Bore {
    /// inner diameter at the mouthpiece (cm)
    pub mouth: f64,
    /// inner diameter at the far end (cm)
    pub bell: f64,
    /// how the bore widens along its length: 1 is a cone, more widens later
    pub flare: f64,
    /// the longest the bore gets (cm), for its lowest drone
    pub max_length: f64,
    /// the shortest (cm), for its highest
    pub min_length: f64,
    /// sections along it: the longest bore's are `max_length / sections` long
    pub sections: usize,
    /// viscous loss against the engine's (fixed at 700 Hz, where a drone and its first harmonics
    /// lose about 0.4 of that, and heat exchange with the wall adds about half again)
    pub loss: f64,
}

/// A eucalyptus-sized bore: 3 cm at the mouthpiece, 6 cm at the end. Its lengths put held lips'
/// drones from just under A1 (55 Hz) to just over F♯3 (185 Hz): a key at either end plays in tune,
/// and G3 is far enough past the top for a keyboard to play it an octave down.
pub const BORE: Bore = Bore { mouth: 3.0, bell: 6.0, flare: 2.0, max_length: 213.5, min_length: 61.0, sections: 96, loss: 0.6 };

impl Bore {
    /// Cross-section areas, mouthpiece to far end (cm²).
    pub fn areas(&self) -> Vec<f64> {
        (0..self.sections)
            .map(|i| {
                let u = (i as f64 + 0.5) / self.sections as f64;
                let d = self.mouth + (self.bell - self.mouth) * pow(u, self.flare);
                PI * d * d / 4.0
            })
            .collect()
    }

    /// The bore's first `count` resonances (Hz) cut to `length` (cm): the peaks of the engine's own
    /// linearised network of it, driven by a flow at the mouthpiece (its input impedance's maxima).
    /// Allocates: call it off the audio thread.
    pub fn resonances(&self, length: f64, count: usize) -> Vec<f64> {
        let mut net = AirwayNetwork::new(96000.0);
        let tube = net.add_tube(TubeSpec::new("bore", self.sections, length, Area::Profile(self.areas())).viscous(self.loss));
        net.add_radiation(tube.last_node());
        net.finalize();
        let el = net.linear_elements();
        // a closed pipe's odd quarter waves, which a widening bore raises: its first `count` peaks
        // lie above 0.8 of the first and below 2·count + 1 of it
        let quarter = C_SOUND / (4.0 * length);
        let coarse = linspace(0.8 * quarter, (2 * count + 1) as f64 * quarter, 800 * count + 1);
        let step = coarse[1] - coarse[0];
        let peaks = find_peaks(&coarse, &transfer_function(&el, tube.first_node(), &coarse, &[]).mag, 0.0);
        peaks
            .iter()
            .take(count)
            .map(|near| {
                let fine = linspace(near.freq - 2.0 * step, near.freq + 2.0 * step, 201);
                find_peaks(&fine, &transfer_function(&el, tube.first_node(), &fine, &[]).mag, 0.0)[0].freq
            })
            .collect()
    }

    /// The bore's first resonance (Hz) cut to `length` (cm). Allocates.
    pub fn first_resonance(&self, length: f64) -> f64 {
        self.resonances(length, 1)[0]
    }

    /// The second resonance against the bore's length, drawn as [`Self::resonance`] is, or `None`
    /// for a bore so lossy or flared that it has no second peak at one of its ends. Allocates.
    pub fn second_resonance(&self) -> Option<Tuning> {
        let short = *self.resonances(self.min_length, 2).get(1)?;
        let long = *self.resonances(self.max_length, 2).get(1)?;
        let slope = (1.0 / long - 1.0 / short) / (self.max_length - self.min_length);
        Some(Tuning { speed: 1.0 / slope, end: 1.0 / (short * slope) - self.min_length })
    }

    /// The first resonance against the bore's length, `speed / (length + end)`, drawn through its
    /// shortest and longest; between them it holds within a cent (`tests/didgeridoo.rs`).
    /// Allocates: call it off the audio thread.
    pub fn resonance(&self) -> Tuning {
        let (short, long) = (self.first_resonance(self.min_length), self.first_resonance(self.max_length));
        let slope = (1.0 / long - 1.0 / short) / (self.max_length - self.min_length);
        Tuning { speed: 1.0 / slope, end: 1.0 / (short * slope) - self.min_length }
    }
}

/// The pressure an [`Embouchure`]'s opening is given at (dyn/cm²): 1 kPa, about a drone's.
pub const P_REF: f64 = 10_000.0;

/// The player's lips on the mouthpiece: a mass on a spring that the pressure across them pushes open.
#[derive(Clone, Copy, Debug)]
pub struct Embouchure {
    /// width of the buzzing slit (cm)
    pub width: f64,
    /// the width the air's friction between the lips is reckoned with (cm)
    pub slit: f64,
    /// held lips: the player buzzes them at the drone's pitch, swinging open this far at [`P_REF`]
    /// across them (cm), and wider or narrower with the pressure. 0: the lips are left to buzz by
    /// themselves, a valve the bore's pressure drives.
    pub swing: f64,
    /// how much of a held swing is spent shut: 0 is half of each cycle, 0.3 is 0.6 of it
    pub shut: f64,
    /// how wide held lips swing tightened into the toot, against relaxed: tighter lips move less
    pub tight_swing: f64,
    /// the breath's hiss: how loud the air's turbulence between the lips is (the engine's own
    /// gain for a jet; 0: none). It comes and goes with each puff.
    pub hiss: f64,
    /// how far [`P_REF`] across the lips parts them, held there (cm): their compliance, which
    /// stays the same as they're tuned, so tighter lips are stiffer and lighter
    pub opening: f64,
    /// damping ratio
    pub damping: f64,
    /// rest opening (cm): above 0 the lips leak, below they're pressed together
    pub rest: f64,
    /// the pressure surface of the channel between the lips against their outer one (0: none)
    pub channel: f64,
    /// the lips' frequency against the bore's first resonance, relaxed (the drone)
    pub relaxed: f64,
    /// and tightened all the way, to the second resonance (the toot)
    pub tight: f64,
    /// how far the relaxed lips pull the drone above the bore's first resonance at full breath
    /// (cents), which a drone's length allows for (`examples/tune.rs` measures it)
    pub pull: f64,
}

/// Held lips. They swing 0.5 cm open at 1 kPa across them and are shut for 0.6 of each cycle, one
/// puff a cycle. A listener called this drone close to a real one. At 0.2 its bands sit nearer
/// the middle of three recorded players' but 5 to 9 dB of everything above 300 Hz goes, the
/// mouth's vowels with it, and what is left was heard as an engine. `tight_swing` under 1
/// darkens the toot and `hiss` adds the breath's noise between the harmonics; both were tried
/// with 0.2 and are off.
/// Held 40 cents above the bore's resonance, the drone is in tune at every length and breath.
///
/// `opening`, `damping`, `rest`, `channel` and the ratios tune the valve the lips are with `swing`
/// at 0: relaxed at 0.65 of the first resonance it locks near the drone and shuts for a quarter of
/// each cycle, but lets two puffs through a cycle, which combs the drone's harmonics every 290 Hz,
/// and its pitch rises 30 cents for a doubling of the breath.
pub const EMBOUCHURE: Embouchure = Embouchure { width: 1.8, slit: 0.6, swing: 0.5, shut: 0.3, tight_swing: 1.0, hiss: 0.0, opening: 0.08, damping: 0.05, rest: -0.04, channel: 0.5, relaxed: 0.65, tight: 1.625, pull: 40.0 };

/// A first resonance against the bore's length: `speed / (length + end)`, `end` the far
/// opening's end correction. A profile stretched in length keeps it within a cent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub speed: f64,
    pub end: f64,
}

impl Tuning {
    pub fn length(&self, hz: f64) -> f64 {
        self.speed / hz - self.end
    }
    pub fn hz(&self, length: f64) -> f64 {
        self.speed / (length + self.end)
    }
}

/// The lips on the mouthpiece: the engine's `LipReed`, an outward-striking mass on a spring,
/// m·h'' + r·h' + k·(h − h0) = S·(p_mouth − p_bore), with the channel between them as well. The
/// mouth's pressure acts on the channel's walls too, less the jet's dynamic pressure ρv²/2
/// (Bernoulli). While the flow is steady the jet takes all of the drop and the channel adds
/// nothing; as the lips part, the air is slow to follow and the channel pushes them open, and as
/// they close it is slow to stop, and the channel pulls them shut.
#[derive(Clone, Debug)]
pub struct Lips {
    h: f64,
    v: f64,
    /// natural frequency (Hz)
    pub f: f64,
    /// damping ratio
    pub zeta: f64,
    /// rest opening (cm): >0 leaks, <0 pressed together
    pub h0: f64,
    /// slit width (cm)
    pub width: f64,
    /// outer pressure surface per unit mass (cm²/g)
    pub surface_per_mass: f64,
    /// the channel's pressure surface against the outer one
    pub channel: f64,
    dt: f64,
    /// opening area now (cm²)
    pub opening: f64,
    /// held lips' swing at [`P_REF`] (cm; 0: a valve), the share of it spent shut, their pitch
    /// now (Hz) and where they are in their cycle
    pub swing: f64,
    pub shut: f64,
    pub held_hz: f64,
    phase: f64,
}

impl Lips {
    fn new(fs: f64) -> Self {
        Lips { h: 0.0, v: 0.0, f: 70.0, zeta: 0.1, h0: 0.0, width: 1.8, surface_per_mass: 1.0, channel: 0.0, dt: 1.0 / fs, opening: 0.0, swing: 0.0, shut: 0.0, held_hz: 70.0, phase: 0.0 }
    }

    /// Advance one sample with the pressure across the lips (mouth − bore, dyn/cm²), the flow
    /// through them (cm³/s) and the pressure across them over the last cycles; returns the
    /// opening area (cm²).
    #[inline]
    fn next(&mut self, dp: f64, flow: f64, dp_mean: f64) -> f64 {
        if self.swing > 0.0 {
            // held: the breath's pressure sets how wide they swing, the player how fast
            self.phase += self.held_hz * self.dt;
            self.phase -= self.phase.floor();
            let wide = self.swing * clamp(dp_mean / P_REF, 0.0, 2.0);
            self.h = wide * (sin(2.0 * PI * self.phase) - self.shut);
            self.v = 0.0;
            self.opening = if self.h > 0.0 { self.h * self.width } else { 0.0 };
            return self.opening;
        }
        let w = 2.0 * PI * self.f;
        // the channel's pressure over the bore's: the drop the jet hasn't taken. Past closing, the
        // air's inertia would ask for a jet faster than any drop drives: held to twice the drop.
        let jet = if self.opening > 1e-6 { 0.5 * RHO * (flow / self.opening) * (flow / self.opening) } else { 0.0 };
        let channel = dp - js_min(jet, 2.0 * dp.abs() + 1000.0);
        let acc = self.surface_per_mass * (dp + self.channel * channel) - 2.0 * self.zeta * w * self.v - w * w * (self.h - self.h0);
        // semi-implicit Euler, the collisions as the engine's `LipReed` has them
        self.v += acc * self.dt;
        self.h += self.v * self.dt;
        if self.h < -0.05 {
            self.h = -0.05;
            if self.v < 0.0 {
                self.v = 0.0;
            }
        }
        if self.h > 0.8 {
            self.h = 0.8;
            if self.v > 0.0 {
                self.v = 0.0;
            }
        }
        self.opening = if self.h > 0.0 { self.h * self.width } else { 0.0 };
        self.opening
    }
}

/// The instrument at the lips: the bore, the lips' port into it, and the lips.
#[derive(Clone, Debug)]
pub struct Didgeridoo {
    /// the player's last oral node, behind the lips
    mouth: usize,
    bore: Tube,
    port: usize,
    /// the gain of the turbulence between the lips
    pub hiss: f64,
    /// held lips' swing relaxed (cm at [`P_REF`]), and tightened against that
    swing: f64,
    tight_swing: f64,
    pub lips: Lips,
    areas: Vec<f64>,
    /// the bore's first resonance against its length, which the lips are tuned from
    resonance: Tuning,
    /// the lips' opening per pressure across them (cm per dyn/cm²)
    compliance: f64,
    /// held lips: how far above the bore's resonance they're held (a ratio), the second
    /// resonance against the bore's length, and the lips' ratios relaxed and tight
    pull: f64,
    second: Tuning,
    relaxed: f64,
    tight: f64,
    /// the bore's shortest and longest (cm)
    shortest: f64,
    longest: f64,
    /// the length the notes cut the bore to (cm), gliding toward `length_target`
    pub slide: f64,
    pub length_target: f64,
    /// time constant of a change of length (s)
    pub glide: f64,
    /// the pitch wheel: a ratio the drone is bent by, which `bend_now` follows in [`BEND_GLIDE`]
    pub bend: f64,
    pub bend_now: f64,
    /// the bore's length now (cm): the slide, bent, within the bore's range
    pub length: f64,
    /// the lips' frequency against the bore's first resonance at its length now
    pub lip_ratio: f64,
    /// the pressure across the lips (dyn/cm²) and the flow through them (cm³/s), over about 50 ms
    pub dp_mean: f64,
    pub flow_mean: f64,
    /// the lips' opening (cm²), the flow through them (cm³/s) and the pressures either side of
    /// them (dyn/cm²), all at the last step the network took
    pub opening_now: f64,
    pub flow_now: f64,
    pub mouth_pressure: f64,
    pub bore_pressure: f64,
    smooth: f64,
}

impl Didgeridoo {
    fn attach(net: &mut AirwayNetwork, mouth: usize, bore: &Bore, lips: &Embouchure, resonance: Tuning, second: Tuning, length: f64) -> (Self, usize) {
        let areas = bore.areas();
        let tube = net.add_tube(TubeSpec::new("didgeridoo", bore.sections, length, Area::Profile(areas.clone())).viscous(bore.loss));
        // a slit as wide as the lips; the jet's kinetic energy is lost in the mouthpiece, as at the glottis
        let port = net.add_port(mouth, tube.first_node(), PortSpec::new(0.0, 0.3).kinetic(0.3, 1.0).slit(lips.slit));
        let rad = net.add_radiation(tube.last_node());
        let mut reed = Lips::new(net.fs);
        reed.width = lips.width;
        reed.zeta = lips.damping;
        reed.h0 = lips.rest;
        reed.channel = lips.channel;
        reed.swing = lips.swing;
        reed.shut = lips.shut;
        let smooth = 1.0 - exp(-1.0 / (0.05 * net.fs));
        let mut d = Didgeridoo {
            mouth,
            bore: tube,
            port,
            hiss: lips.hiss,
            swing: lips.swing,
            tight_swing: lips.tight_swing,
            lips: reed,
            areas,
            resonance,
            compliance: lips.opening / P_REF,
            pull: pow(2.0, lips.pull / 1200.0),
            second,
            relaxed: lips.relaxed,
            tight: lips.tight,
            shortest: bore.min_length,
            longest: bore.max_length,
            slide: length,
            length_target: length,
            glide: 0.04,
            bend: 1.0,
            bend_now: 1.0,
            length,
            lip_ratio: lips.relaxed,
            dp_mean: 0.0,
            flow_mean: 0.0,
            opening_now: 0.0,
            flow_now: 0.0,
            mouth_pressure: 0.0,
            bore_pressure: 0.0,
            smooth,
        };
        d.tune_lips();
        d.lips.held_hz = d.held_target();
        (d, rad)
    }

    /// Where held lips are held (Hz): above the bore's first resonance, or its second once they're
    /// tightened past halfway.
    fn held_target(&self) -> f64 {
        let tightness = (self.lip_ratio - self.relaxed) / (self.tight - self.relaxed);
        if tightness > 0.5 { pow(self.pull, TOOT_PULL) * self.second.hz(self.length) } else { self.pull * self.resonance.hz(self.length) }
    }

    /// The lips' frequency and stiffness, for their ratio and the bore's length now.
    fn tune_lips(&mut self) {
        let w = 2.0 * PI * self.lip_ratio * self.resonance.hz(self.length);
        self.lips.f = w / (2.0 * PI);
        self.lips.surface_per_mass = self.compliance * w * w;
    }
}

impl LipLoad for Didgeridoo {
    fn control(&mut self, net: &mut AirwayNetwork, dt: f64) {
        self.slide += (self.length_target - self.slide) * (1.0 - exp(-dt / js_max(self.glide, 1e-4)));
        self.bend_now += (self.bend - self.bend_now) * (1.0 - exp(-dt / BEND_GLIDE));
        let r = self.resonance;
        self.length = clamp(r.length(r.hz(self.slide) * self.bend_now), self.shortest, self.longest);
        net.set_tube_targets(self.bore, &self.areas, Some(self.length), None);
        self.tune_lips();
        // held lips slide to a new pitch as lips do, in their own time
        let to = self.held_target();
        let step = 1.0 - exp(-dt / HELD_GLIDE);
        self.lips.held_hz *= pow(to / self.lips.held_hz, step);
        if self.swing > 0.0 {
            let tightness = (self.lip_ratio - self.relaxed) / (self.tight - self.relaxed);
            let wide = self.swing * if tightness > 0.5 { self.tight_swing } else { 1.0 };
            self.lips.swing += (wide - self.lips.swing) * step;
        }
    }

    #[inline]
    fn sample(&mut self, net: &mut AirwayNetwork) {
        let dp = net.p[self.mouth] - net.p[self.bore.first_node()];
        // the network's flow and pressures are from its last step, with the opening it had then
        self.opening_now = self.lips.opening;
        let a = self.lips.next(dp, net.u[self.port], self.dp_mean);
        net.set_port_area(self.port, a);
        self.dp_mean += (dp - self.dp_mean) * self.smooth;
        self.flow_mean += (net.u[self.port] - self.flow_mean) * self.smooth;
        self.flow_now = net.u[self.port];
        self.mouth_pressure = net.p[self.mouth];
        self.bore_pressure = net.p[self.bore.first_node()];
    }

    fn noise(&self) -> Option<NoiseSpec> {
        // the jet between the lips: into the bore as the air goes out, into the mouth if it comes
        // back. The network makes it from the flow through the port, sample by sample, so it is
        // there only while the lips are open.
        (self.hiss > 0.0).then(|| NoiseSpec::new(self.port, self.bore.branch_base, self.port, self.hiss).band(HISS_BAND.1, HISS_BAND.0))
    }

    fn box_clone(&self) -> Box<dyn LipLoad> {
        Box::new(self.clone())
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

/// The band of the hiss between the lips (Hz).
const HISS_BAND: (f64, f64) = (80.0, 400.0);

/// The vowels the mouth control moves the tongue through, back to front.
pub const MOUTH_VOWELS: [&str; 5] = ["u", "o", "ɑ", "e", "i"];
/// What the mouth control moves: the tongue, the larynx, and the jaw (which half follows the vowel,
/// since the lips stay on the mouthpiece).
const TONGUE: [ArticKey; 7] = [ArticKey::TbX, ArticKey::TbY, ArticKey::TtX, ArticKey::TtY, ArticKey::Root, ArticKey::Larynx, ArticKey::Jaw];
/// The jaw while playing, and how much of a vowel's own jaw it takes.
const JAW: f64 = 0.35;
const JAW_SHARE: f64 = 0.4;
/// The lips' channel behind the buzzing slit, open enough not to throttle the flow.
const LIP_CHANNEL: f64 = 1.0;
/// Lung pressure at full breath (cmH₂O).
pub const PRESSURE: f64 = 14.0;
/// The voice's output gain against a singer's, for the drone at [`DEFAULT_DRONE`]: a bore's bell
/// radiates far more than lips do, and the voice's own limiter (at 0.75) would flatten it.
pub const OUTPUT: f64 = 0.2;
/// How quickly the level follows the bore's length (s).
const LEVEL_GLIDE: f64 = 0.005;
/// The valve's toot against its drone's. Its bell radiates about 9 dB more than the drone's (the
/// pressure is the flow's derivative, and the toot is 2.3 times higher), which would hit the
/// voice's limiter. Turned down by this, it is about 3 dB above the drone: an accent.
pub const TOOT_LEVEL: f64 = 0.5;
/// Held lips' toot against their drone's: at an even breath under 7.5 dB over the drone across
/// the range, and about 10 dB over it pushed in a rhythm (a recorded player's: about 13).
pub const HELD_TOOT_LEVEL: f64 = 0.7;
/// How quickly the level follows the lips tightening (s): smooth, but within the toot's onset.
const TOOT_GLIDE: f64 = 0.02;
/// The throat while held lips play (cm²): narrower than the engine's own opening for a breath
/// (about 0.3), which keeps about 3 dB more of 300-500 Hz in the drone. It can't be much narrower:
/// a tongue that opens the mouth takes air from the lips until the throat has made it up, and at
/// 0.045 cm² a move from "oo" to "ah" took 13 dB off the drone for a fifth of a second.
pub const THROAT: f64 = 0.12;
/// Held lips' level against the valve's: they open wider, and each puff is sharper. Low enough
/// that a toot pushed in a rhythm stays under the voice's limiter.
const HELD_LEVEL: f64 = 0.5;
/// How far above the second resonance held lips toot, against how far above the first they drone.
const TOOT_PULL: f64 = 0.5;
/// How quickly held lips reach a new pitch (s).
const HELD_GLIDE: f64 = 0.012;
/// How quickly the bore follows the pitch wheel (s): smooths its steps, and bends with it at once
/// whatever a slide between notes takes.
pub const BEND_GLIDE: f64 = 0.01;

fn tongue_of(ipa: &str, body: BodyMix) -> [f64; 7] {
    let v = vowel_artic(ipa, body).unwrap_or_default();
    TONGUE.map(|k| v.get(k).unwrap_or_else(|| NEUTRAL.get(k)))
}

/// Where the tongue stops the air on its way to the lips: behind the teeth, the "d" of
/// did-ge-ri-doo, or at the soft palate, its "g".
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stop {
    Tip,
    Back,
}

/// What a stop moves, and where to: the engine's own "d" and "g".
const STOP_KEYS: [ArticKey; 5] = [ArticKey::TtX, ArticKey::TtY, ArticKey::TbX, ArticKey::TbY, ArticKey::Jaw];

fn stop_of(ipa: &str, body: BodyMix) -> ArticPatch {
    phoneme(ipa, body).map(|p| p.targets).unwrap_or_default()
}

/// The drone a new player starts on (Hz): D2.
pub const DEFAULT_DRONE: f64 = 73.42;

/// A head playing a didgeridoo. Build it off the audio thread; after that nothing allocates.
#[derive(Clone, Debug)]
pub struct Player {
    pub voice: HumanVoice,
    tongue: [[f64; 7]; 5],
    /// the tongue's stops ([`Stop::Tip`], [`Stop::Back`]), the vowel it is at, and the stop it is making
    stops: [ArticPatch; 2],
    mouth: f64,
    stop: (Stop, f64),
    pub bore: Bore,
    pub lips: Embouchure,
    /// the bore's first resonance against its length, which a drone is cut to
    pub tuning: Tuning,
    /// the voice's output gain for the bore at `level_length` (cm)
    gain: f64,
    level_length: f64,
    /// the bore's length the level follows now (cm), and how far it moves each output sample
    level_now: f64,
    level_step: f64,
    /// the level for the lips' tightness now, toward [`TOOT_LEVEL`], and its step
    toot_now: f64,
    toot_step: f64,
    toot_level: f64,
    /// the throat while playing: the opening between the folds (cm²). Below 0, the engine's own
    /// for a breath (about 0.3).
    pub throat: f64,
}

impl Player {
    pub fn new(fs_out: f64, body: BodyMix) -> Self {
        Self::with(fs_out, body, BORE, EMBOUCHURE)
    }

    pub fn with(fs_out: f64, body: BodyMix, bore: Bore, lips: Embouchure) -> Self {
        let tuning = bore.resonance();
        // held lips toot on the second resonance (the valve finds it by itself); a bore without
        // one toots where a plain one's would be, 2.35 times the first
        let second = if lips.swing > 0.0 { bore.second_resonance() } else { None }.unwrap_or(Tuning { speed: 2.35 * tuning.speed, end: tuning.end });
        let length = clamp(tuning.length(DEFAULT_DRONE * pow(2.0, -lips.pull / 1200.0)), bore.min_length, bore.max_length);
        let voice = HumanVoice::with_lip_load(fs_out, body.body(), oversample_for(fs_out), |net, mouth| {
            let (d, rad) = Didgeridoo::attach(net, mouth, &bore, &lips, tuning, second, length);
            (Box::new(d) as Box<dyn LipLoad>, rad)
        });
        let gain = voice.output_gain * OUTPUT * if lips.swing > 0.0 { HELD_LEVEL } else { 1.0 };
        let level_step = 1.0 - exp(-1.0 / (LEVEL_GLIDE * fs_out));
        let toot_step = 1.0 - exp(-1.0 / (TOOT_GLIDE * fs_out));
        let mut p = Player {
            voice,
            tongue: MOUTH_VOWELS.map(|v| tongue_of(v, body)),
            stops: [stop_of("d", body), stop_of("g", body)],
            mouth: 0.5,
            stop: (Stop::Tip, 0.0),
            bore,
            lips,
            tuning,
            gain,
            level_length: length,
            level_now: length,
            level_step,
            toot_now: 1.0,
            toot_step,
            toot_level: if lips.swing > 0.0 { HELD_TOOT_LEVEL } else { TOOT_LEVEL },
            throat: if lips.swing > 0.0 { THROAT } else { -1.0 },
        };
        p.source(&SourcePatch { voiced: Some(false), pressure: Some(PRESSURE), breathiness: Some(1.0), ..Default::default() });
        p.voice.set_gate(0.0);
        p.set_mouth(0.5);
        p
    }

    /// Change the voice's source, keeping the throat as the player holds it: the engine opens the
    /// folds wide for a breath, and a player narrows them, which leaves the mouth's resonances sharp.
    fn source(&mut self, patch: &SourcePatch) {
        self.voice.set_source(patch);
        if self.throat >= 0.0 && !self.voice.source.voiced {
            // no abduction, and the gap between the arytenoids as the whole opening
            self.voice.set_source(&SourcePatch { breathiness: Some(-2.0), ..Default::default() });
            self.voice.glottis.params.chink = self.throat;
        }
    }

    /// Hold the throat at an opening (cm²); below 0, as the engine has it for a breath.
    pub fn set_throat(&mut self, cm2: f64) {
        self.throat = cm2;
        let breathiness = if cm2 < 0.0 { Some(1.0) } else { None };
        self.source(&SourcePatch { breathiness, ..Default::default() });
    }

    fn instrument(&mut self) -> &mut Didgeridoo {
        self.voice.airway.lip_load_mut::<Didgeridoo>().expect("a didgeridoo at the lips")
    }

    /// How far the lips pull the drone above the bore's resonance, as a ratio.
    fn pull(&self) -> f64 {
        pow(2.0, self.lips.pull / 1200.0)
    }

    /// The lowest and highest drones the bore reaches (Hz).
    pub fn range(&self) -> (f64, f64) {
        let pull = self.pull();
        (pull * self.tuning.hz(self.bore.max_length), pull * self.tuning.hz(self.bore.min_length))
    }

    /// Cut the bore for a drone (Hz); it glides there over `glide` seconds.
    pub fn set_drone(&mut self, hz: f64) {
        let length = self.tuning.length(hz / self.pull());
        self.set_length(length);
    }

    /// Cut the bore to a length (cm), within its range.
    pub fn set_length(&mut self, cm: f64) {
        let (lo, hi) = (self.bore.min_length, self.bore.max_length);
        self.instrument().length_target = clamp(cm, lo, hi);
    }

    pub fn set_glide(&mut self, seconds: f64) {
        self.instrument().glide = seconds;
    }

    /// Bend the drone by a ratio (the pitch wheel): the bore follows it in [`BEND_GLIDE`], on top
    /// of any slide, within its range.
    pub fn set_bend(&mut self, ratio: f64) {
        self.instrument().bend = js_max(ratio, 1e-3);
    }

    /// Tighten the lips, 0 relaxed (the drone) to 1 (the toot, the bore's second resonance).
    pub fn set_toot(&mut self, x: f64) {
        let ratio = lerp(self.lips.relaxed, self.lips.tight, clamp(x, 0.0, 1.0));
        self.set_lip_ratio(ratio);
    }

    /// The lips' frequency against the bore's first resonance, directly.
    pub fn set_lip_ratio(&mut self, ratio: f64) {
        self.instrument().lip_ratio = ratio;
    }

    /// The breath, 0 (none) to 1 (full pressure).
    pub fn set_breath(&mut self, x: f64) {
        self.voice.set_gate(x);
    }

    /// Lung pressure at full breath (cmH₂O).
    pub fn set_pressure(&mut self, cm_h2o: f64) {
        self.source(&SourcePatch { pressure: Some(cm_h2o), ..Default::default() });
    }

    /// The tongue, 0 (an "oo") through "o", "ah" and "e" to 1 (an "ee").
    pub fn set_mouth(&mut self, x: f64) {
        self.mouth = clamp(x, 0.0, 1.0);
        self.shape_mouth();
    }

    /// Stop the air with the tongue, 0 (out of the way) to 1 (shut), as a player does to start a
    /// beat: the drone dips while it is shut and comes back with a burst as it lets go.
    pub fn set_stop(&mut self, place: Stop, x: f64) {
        self.stop = (place, clamp(x, 0.0, 1.0));
        self.shape_mouth();
    }

    fn shape_mouth(&mut self) {
        let s = self.mouth * (MOUTH_VOWELS.len() - 1) as f64;
        let i = (s as usize).min(MOUTH_VOWELS.len() - 2);
        let t = s - i as f64;
        let mut patch = ArticPatch::default()
            .with(ArticKey::LipAp, LIP_CHANNEL)
            .with(ArticKey::LipProt, NEUTRAL.lip_prot)
            .with(ArticKey::LipWidth, NEUTRAL.lip_width)
            .with(ArticKey::Velum, NEUTRAL.velum);
        for (j, k) in TONGUE.iter().enumerate() {
            let v = lerp(self.tongue[i][j], self.tongue[i + 1][j], t);
            patch = patch.with(*k, if *k == ArticKey::Jaw { lerp(JAW, v, JAW_SHARE) } else { v });
        }
        let (place, shut) = self.stop;
        if shut > 0.0 {
            let to = &self.stops[if place == Stop::Tip { 0 } else { 1 }];
            for k in STOP_KEYS {
                if let (Some(from), Some(to)) = (patch.get(k), to.get(k)) {
                    patch = patch.with(k, lerp(from, to, shut));
                }
            }
        }
        // the tip rides the tongue's body unless it is making the stop
        self.voice.set_articulation(&patch, Some(!(shut > 0.0 && place == Stop::Tip)));
    }

    /// Sing into it at a pitch (Hz), or stop singing (`None`).
    pub fn set_voice(&mut self, hz: Option<f64>) {
        match hz {
            Some(f0) => self.source(&SourcePatch { voiced: Some(true), f0: Some(f0), breathiness: Some(1.0), ..Default::default() }),
            None => self.source(&SourcePatch { voiced: Some(false), ..Default::default() }),
        }
    }

    /// Render the next samples. The level follows the bore's length and the lips' tightness,
    /// sample by sample (a bell's radiated pressure is its flow's derivative, so unmatched a short
    /// bore's drone is 13 dB louder than the longest's, and the toot 9 dB louder than the drone),
    /// which keeps the output independent of how the samples are blocked.
    pub fn render(&mut self, out: &mut [f32]) {
        let end = self.tuning.end;
        let (relaxed, tight) = (self.lips.relaxed, self.lips.tight);
        for o in out.chunks_mut(1) {
            let d = self.instrument();
            let (length, ratio) = (d.length, d.lip_ratio);
            self.level_now += (length - self.level_now) * self.level_step;
            let tightness = clamp((ratio - relaxed) / (tight - relaxed), 0.0, 1.0);
            // held lips jump to the toot past halfway (`Didgeridoo::held_target`), and the level with them
            let toot = if self.lips.swing > 0.0 { if tightness > 0.5 { 1.0 } else { 0.0 } } else { tightness };
            self.toot_now += (lerp(1.0, self.toot_level, toot) - self.toot_now) * self.toot_step;
            self.voice.output_gain = self.gain * self.toot_now * (self.level_now + end) / (self.level_length + end);
            self.voice.render(o);
        }
    }

    /// The lips' opening now (cm²), for a picture of them.
    pub fn lip_opening(&mut self) -> f64 {
        self.instrument().lips.opening
    }

    /// The lips' opening (cm²), the flow through them (cm³/s), and the pressures behind and in front
    /// of them (dyn/cm²), all at the same step of the network, for a picture of the buzz.
    pub fn lip_state(&mut self) -> (f64, f64, f64, f64) {
        let d = self.instrument();
        (d.opening_now, d.flow_now, d.mouth_pressure, d.bore_pressure)
    }

    /// The bore's length now (cm), bent.
    pub fn length(&mut self) -> f64 {
        self.instrument().length
    }

    /// The pressure across the lips, over about 50 ms (kPa).
    pub fn lip_pressure(&mut self) -> f64 {
        self.instrument().dp_mean / 10_000.0
    }

    /// The flow through the lips, over about 50 ms (L/s).
    pub fn lip_flow(&mut self) -> f64 {
        self.instrument().flow_mean / 1000.0
    }
}
