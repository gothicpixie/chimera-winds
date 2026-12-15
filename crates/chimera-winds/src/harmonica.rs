//! A ten-hole Richter harmonica in C. The CHIMERA lungs drive air in either direction
//! through the comb, the moving reed slots, the covers and the opening between the hands.
//! A player can sound one hole or play a chord or tongue-block a split interval.
//!
//! In the original mode the score prescribes locked frequency. With
//! tract loading the shared mode uses a pressure-dependent participation
//! estimate from the moving articulation. Overbends still require a cue.
//!
//! ```
//! use chimera::anatomy::human::BodyMix;
//! use chimera_winds::harmonica::{Player, Fingering, Direction};
//! let mut harp = Player::new(48_000.0, BodyMix::MALE);
//! harp.play(Fingering::new(3, Direction::Draw).unwrap());
//! harp.set_breath(0.8);
//! harp.set_bend(1.0); // B flat
//! harp.render(&mut [0.0; 8192]);
//! ```
use chimera::airway::network::{AirwayNetwork, Area, NoiseSpec, PortSpec, Tube, TubeSpec, tiny};
use chimera::anatomy::human::{ArticKey, ArticPatch, BodyMix, NEUTRAL};
use chimera::math::{TAU, exp, lerp, pow, sin, sqrt};
use chimera::phonetics::planner::vowel_artic;
use chimera::voice::human_airway::LipLoad;
use chimera::voice::human_voice::{HumanVoice, SourcePatch, oversample_for};
use std::any::Any;
mod dynamics;

const BLOW: [u8; 10] = [60, 64, 67, 72, 76, 79, 84, 88, 91, 96];
const DRAW: [u8; 10] = [62, 67, 71, 74, 77, 81, 83, 86, 89, 93];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Blow,
    Draw,
}

impl Direction {
    fn sign(self) -> f64 {
        match self {
            Self::Blow => 1.,
            Self::Draw => -1.,
        }
    }
    fn pitches(self) -> &'static [u8; 10] {
        match self {
            Self::Blow => &BLOW,
            Self::Draw => &DRAW,
        }
    }
}

fn bound(x: f64, max: f64) -> f64 {
    if x.is_finite() { x.clamp(0., max) } else { 0. }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fingering {
    /// One-based, from bass to treble.
    pub hole: u8,
    pub direction: Direction,
    /// Semitones down from the natural note.
    pub bend: f64,
}

impl Fingering {
    pub fn new(hole: u8, direction: Direction) -> Option<Self> {
        (1..=10).contains(&hole).then_some(Self {
            hole,
            direction,
            bend: 0.,
        })
    }

    /// Choose a straight note first, preferring 2 draw over 3 blow for G4.
    /// Missing notes outside the ordinary bend range return None.
    pub fn from_midi(midi: u8) -> Option<Self> {
        for bent in [false, true] {
            for hole in 1..=10 {
                for direction in [Direction::Blow, Direction::Draw] {
                    let mut note = Self {
                        hole,
                        direction,
                        bend: 0.,
                    };
                    let down = note.midi() - f64::from(midi);
                    if (down == 0. && !bent) || (bent && down > 0. && down <= note.max_bend()) {
                        note.bend = down;
                        return Some(note);
                    }
                }
            }
        }
        None
    }
    /// Opening-reed technique for the six gaps within C4–C7.
    /// Direction denotes the breath. The opposite plate sounds.
    pub fn overbend(midi: u8) -> Option<Self> {
        let hole = match midi {
            63 => 1, 75 => 4, 78 => 5, 82 => 6, 85 => 7, 92 => 9,
            _ => return None,
        };
        Self::new(hole, if hole <= 6 { Direction::Blow } else { Direction::Draw })
    }

    fn index(self) -> usize {
        usize::from(self.hole.clamp(1, 10) - 1)
    }

    /// Conventional bend limit in semitones, one semitone above the other reed.
    pub fn max_bend(self) -> f64 {
        let i = self.index();
        f64::from(self.direction.pitches()[i].saturating_sub(BLOW[i].min(DRAW[i]) + 1))
    }
    pub fn midi(self) -> f64 {
        f64::from(self.direction.pitches()[self.index()]) - bound(self.bend, self.max_bend())
    }
}

/// A continuous lip span of one to five holes and an optional continuous tongue block.
/// Both intervals are inclusive, numbered 1 to 10. The two outside edges can
/// sound at once, e.g. 1 and 4, with 2 and 3 under the tongue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Embouchure {
    first: u8,
    last: u8,
    blocked: Option<(u8, u8)>,
}

impl Embouchure {
    pub fn new(first: u8, last: u8) -> Option<Self> {
        (first > 0 && first <= last && last <= 10 && last - first < 5).then_some(Self {
            first,
            last,
            blocked: None,
        })
    }

    /// Cover part of the span, leaving at least one hole open.
    pub fn block(mut self, first: u8, last: u8) -> Option<Self> {
        if first < self.first || first > last || last > self.last || (self.first, self.last) == (first, last) {
            return None;
        }
        self.blocked = Some((first, last));
        Some(self)
    }

    /// The melody hole must remain open even under a complete tongue seal.
    pub fn supports(self, lead: u8) -> bool {
        (self.first..=self.last).contains(&lead) && !self.blocked.is_some_and(|(a, b)| (a..=b).contains(&lead))
    }

    fn openings(self, seal: f64, width: f64) -> [f64; 10] {
        let mut weights = [0.; 10];
        weights[usize::from(self.first - 1)..usize::from(self.last)].fill(1.);
        if let Some((a, b)) = self.blocked {
            // In plan view an opening spans [hole-1, hole]. A pointed tip
            // contacts one hole pitch, a flat tip fills the selected block.
            let left = f64::from(a - 1) + 0.5 * (1. - width) * f64::from(b - a);
            let right = f64::from(a - 1 + b) - left;
            for hole in a..=b {
                let edge = f64::from(hole);
                let contact = (edge.min(right) - (edge - 1.).max(left)).max(0.);
                weights[usize::from(hole - 1)] = 1. - seal * contact;
            }
        }
        weights
    }
}

fn rate(ms: f64, fs: f64) -> f64 {
    1. - exp(-1000. / (ms * fs))
}

// At any given instant both reeds of a bent note speak at the same frequency.
// A tongue crosses the plate instead of striking it. Even at the crossing the
// slit along its edges passes some air. The rounded absolute value below
// averages over the edge clearance and the curvature along the tongue.
fn slot(travel: f64, gap: f64) -> f64 {
    let height = gap + travel;
    sqrt(height * height + 0.012)
}

#[derive(Clone, Copy, Debug, Default)]
struct Pair {
    phase: f64,
    aperture: f64,
    bend: f64,
    displaced: f64,
    free_phase: f64,
}

struct Flow {
    area: f64,
    swept: f64,
}

impl Pair {
    fn step(&mut self, freq: f64, share: f64, drive: f64, gap: f64, other: f64, dt: f64) -> Flow {
        self.phase = (self.phase + freq * dt).fract();
        let angle = TAU * self.phase;
        let swing = drive * (1.0 + 0.28 * sin(share * TAU * 0.5));
        let primary = swing * (1. - 0.85 * share) * sin(angle);
        // A neighboring resonance is briefly audible as the free tongue
        // starts. Both plates lock as the pressure establishes the note.
        self.free_phase = (self.free_phase + other * dt).fract();
        let free = 0.21 * (1. - share) * (1. - 0.94 * drive.min(1.)) * sin(TAU * self.free_phase);
        let partner = swing * ((0.05 + 0.89 * share) * sin(angle + 0.42) + free);
        let area = self.aperture * (0.0016 + 0.017 * (slot(primary, gap) + slot(partner, gap)));
        // The reeds also act as small pistons. Differentiate displaced volume
        // (cm³) so each full oscillation transports zero net volume.
        let displacement = self.aperture * 0.0021 * (primary + partner);
        let swept = (displacement - self.displaced) / dt;
        self.displaced = displacement;
        Flow { area, swept }
    }
}

#[derive(Clone, Debug)]
struct Harp {
    comb: Tube,
    covers: Tube,
    vent: usize,
    port: usize,
    dynamics: dynamics::Dynamics,
    reeds: [Pair; 10],
    key: Fingering,
    spread: f64,
    #[cfg(feature = "tongue3")]
    contact: Option<(Embouchure, f64)>,
    shape: Option<[f64; 10]>,
    slide: Option<(f64, f64, f64)>,
    cup: f64,
    hand: f64,
    pressure: f64,
    flow: f64,
    amplitude: f64,
    average: f64,
    tract: f64,
    feedback: f64,
    jet_correction: f64,
    response: [f64; 4],
    target: [f64; 4],
    attack: f64,
    decay: f64,
    move_lips: f64,
    bend_step: f64,
    posture: Option<f64>,
    pitches: [[f64; 10]; 2],
    d_harp: bool,
}

impl Harp {
    fn attach(net: &mut AirwayNetwork, mouth: usize, key: Fingering, d_harp: bool) -> (Self, usize) {
        let comb = net.add_tube(TubeSpec::new("comb", 3, 2.4, Area::Uniform(0.41)));
        net.connect(mouth, comb.first_node());
        let covers = net.add_tube(TubeSpec::new("reed covers", 2, 1.8, Area::Uniform(2.6)));
        let port = net.add_port(
            comb.last_node(),
            covers.first_node(),
            PortSpec::new(0.028, 0.098).slit(1.45).kinetic(0.32, 1.0),
        );
        let hands = net.add_tube(TubeSpec::new("palm opening", 1, 0.84, Area::Uniform(2.14)));
        let vent = net.add_port(
            covers.last_node(),
            hands.first_node(),
            PortSpec::new(1.93, 0.31).kinetic(0.25, 0.8).resistance(8.),
        );
        let rad = net.add_radiation(hands.last_node());
        let fs = net.fs;
        let mut reeds = [Pair::default(); 10];
        reeds[key.index()].aperture = 1.;
        let reference = if d_harp { 440. * pow(2., 2. / 12.) } else { 440. };
        let mut pitches = [BLOW, DRAW].map(|notes| notes.map(|n| reference * pow(2., (f64::from(n) - 69.) / 12.)));
        // Hook trial: raise the D harp's ninth blow reed by twelve cents.
        if d_harp {
            pitches[0][8] *= pow(2., 12. / 1200.);
        }
        (
            Self {
                comb,
                covers,
                port,
                vent,
                dynamics: dynamics::Dynamics::new(fs, pitches),
                reeds,
                key,
                pitches,
                d_harp,
                spread: 0.,
                #[cfg(feature = "tongue3")]
                contact: None,
                shape: None,
                slide: None,
                cup: 0.,
                hand: 0.,
                pressure: 0.,
                flow: 0.,
                amplitude: 0.,
                average: rate(3.8, fs),
                tract: 0.,
                feedback: 0.,
                jet_correction: 0.,
                response: [0.; 4],
                target: [0.; 4],
                attack: rate(10., fs),
                decay: rate(9., fs),
                move_lips: rate(3.2, fs),
                bend_step: rate(9., fs),
                posture: None,
            },
            rad,
        )
    }
}

impl LipLoad for Harp {
    #[cfg(feature = "tongue3")]
    fn tongue_contact(&mut self, width_cm: f64, offset_cm: f64) {
        if let Some((span, seal)) = self.contact
            && let Some((a, b)) = span.blocked
        {
            // 7.5 mm pitch, clip contact to the selected block.
            let centre = 0.5 * f64::from(a + b - 1) + offset_cm / 0.75;
            let half = width_cm / 1.5;
            let mut openings = span.openings(0., 1.);
            for i in a..=b {
                let x = f64::from(i);
                let overlap = (x.min(centre + half) - (x - 1.).max(centre - half)).max(0.);
                openings[i as usize - 1] = 1. - seal * overlap;
            }
            self.shape = Some(openings);
        }
    }

    fn control(&mut self, net: &mut AirwayNetwork, dt: f64) {
        if let Some((from, elapsed, duration)) = self.slide {
            let t = ((elapsed + dt) / duration).min(1.);
            let at = lerp(from, self.key.index() as f64, t*t*(3.-2.*t));
            // Overlap of a one-hole lip opening with the slots under it.
            // The reeds themselves retain their phase, pressure and inertia.
            self.shape = Some(std::array::from_fn(|i| (1.-(i as f64-at).abs()).max(0.)));
            self.slide = (t < 1.).then_some((from, elapsed + dt, duration));
            if self.slide.is_none() { self.shape = None; }
        }
        let follow = 1. - exp(-dt / 0.012);
        for (v, t) in self.response.iter_mut().zip(self.target) {
            *v += follow * (t - *v);
        }
        self.feedback += follow * (self.tract - self.feedback);
        self.hand += (self.cup - self.hand) * (1. - exp(-dt / 0.016));
        // Narrow the exit instead of changing the volume of the cavity,
        // which would pump air even when the player is holding their breath.
        net.set_port_target(self.vent, 0.111 + 1.819 * (1. - self.hand) * (1. - self.hand));
    }

    fn sample(&mut self, net: &mut AirwayNetwork) {
        let left = self.comb.last_node();
        let right = self.covers.first_node();
        let dp = net.p[left] - net.p[right];
        self.pressure += self.average * (dp - self.pressure);
        self.flow += self.average * (net.u[self.port] - self.flow);
        tiny(&mut self.flow);
        tiny(&mut self.pressure);
        // Both plates see the same pressure difference. The old reed dies
        // back when the player reverses the pressure through zero.
        let draw = self.pressure < 0.;
        let level = ((self.pressure.abs() - 230.) / 7100.).clamp(0., 1.8);
        let [gap, travel, onset, _] = self.response;
        let goal = 1.29 * sqrt(level) * (1. + 0.32 * travel);
        self.amplitude += (goal - self.amplitude) * if goal > self.amplitude { self.attack / (1. + 0.65 * onset) } else { self.decay };
        tiny(&mut self.amplitude);
        let index = self.key.index();
        let step = if index >= 8 { -1 } else { 1 };
        let next = (index as isize + step) as usize;
        let third = (index as isize + step * 2) as usize;
        let mut openings = [0.;10];
        let mut lead_bend = 0.;
        let mut lead_share = 0.;
        let mut area = 0.;
        let mut swept = 0.;
        let dt = 1. / net.fs;
        for (i, pair) in self.reeds.iter_mut().enumerate() {
            let weight = if let Some(ref shape) = self.shape {
                shape[i]
            } else if i == index {
                1.
            } else if self.dynamics.over.is_some() {
                0.
            } else if i == next {
                (self.spread * 1.4).min(1.)
            } else if i == third {
                (self.spread * 2. - 1.).max(0.)
            } else {
                0.
            };
            openings[i] = weight;
            if weight == 0. && pair.aperture < 1e-9 {
                *pair = Pair::default();
                continue;
            }
            pair.aperture += (weight - pair.aperture) * self.move_lips;
            let bend = if i == index && draw == (self.key.direction == Direction::Draw) {
                match self.posture {
                    None => self.key.bend,
                    Some(q) => {
                        // Rayleigh quotient for the locked pair. The
                        // partner's squared excursion weights its stiffness
                        // and inertia. Equal modal mass, estimated coupling.
                        let upper = self.pitches[draw as usize][i];
                        let lower = self.pitches[(!draw) as usize][i];
                        if upper > lower && q > 0. && self.dynamics.over.is_none() {
                            let pressure = (self.pressure.abs() - 230.).max(0.);
                            let weight = 5.8 * q * q * pressure / (pressure + 1500.);
                            let ratio = lower / upper;
                            6. * chimera::math::log2((1. + weight) / (1. + weight * ratio * ratio))
                        } else { 0. }
                    }
                }
            } else {
                0.
            };
            pair.bend += (bend - pair.bend) * self.bend_step;
            if pair.bend < 1e-7 {
                pair.bend = 0.;
            }
            // During a breath reversal the lower reed has no ordinary bend.
            // Clear the departing reed's glide as soon as the flow changes sign.
            let (active, partner) = if draw { (DRAW[i], BLOW[i]) } else { (BLOW[i], DRAW[i]) };
            let limit = active.saturating_sub(partner + 1);
            pair.bend = pair.bend.min(f64::from(limit));
            let share = if limit > 0 { pair.bend / f64::from(limit) } else { 0. };
            // A full bend approaches the partner's pitch plus one semitone.
            // Include the D harp's extra tuning interval in that travel.
            let travel = if self.d_harp && i == 8 && !draw {
                pair.bend + 0.12 * share
            } else {
                pair.bend
            };
            if i == index { lead_bend = travel; lead_share = share; }
            let hz = self.pitches[draw as usize][i] * if pair.bend == 0. { 1. } else { pow(2., -travel / 12.) };
            let natural = hz * (1. + 0.0034 * (1.19 - self.amplitude));
            let motion = pair.step(
                natural,
                share,
                self.amplitude,
                (if draw { 0.52 } else { 0.62 }) * (1. + 0.48 * gap),
                self.pitches[(!draw) as usize][i],
                dt,
            );
            area += motion.area;
            swept += motion.swept;
        }
        let mut piston = if draw { -swept } else { swept };
        if self.dynamics.over.is_some() || self.dynamics.target > 0. || self.dynamics.mix > 0. {
            // Bound the feedback and scale it down as the breath ends.
            let ac = dp - self.pressure;
            let force = self.feedback * 0.64 * ac / (850. + ac.abs())
                * (self.pressure.abs() / 2500.).min(1.);
            let independent = self.dynamics.advance(openings, self.pressure, index,
                lead_bend, lead_share, self.response, self.shape.is_none() && self.spread == 0., self.slide.is_some(), force);
            area = lerp(area, independent.area, self.dynamics.mix);
            piston = lerp(piston, independent.swept, self.dynamics.mix);
        }
        net.ext_flow[left] -= piston;
        net.ext_flow[right] += piston;
        net.set_port_area(self.port, area);
    }

    fn noise(&self) -> Option<NoiseSpec> {
        // All holes feed a single simulated port. For N equal parallel slots
        // the combined flow and area grow N-fold. The model uses U²/A for
        // turbulence drive. Approximate the per-slot drive by dividing by
        // the effective count, including partly covered slots during a move.
        let mut gain = 1.16e-5;
        if self.jet_correction > 0. {
            let sum: f64 = self.reeds.iter().map(|p| p.aperture).sum();
            let power: f64 = self.reeds.iter().map(|p| p.aperture * p.aperture).sum();
            if sum > 1e-6 {
                gain *= lerp(1., power / (sum * sum), self.jet_correction);
            }
        }
        // A narrow treble slot exposes more edge per unit open area.
        // Use the same flow-driven jet source, smoothed across slides.
        let upper = ((self.dynamics.span_pitch(self.key) - 78.) / 12.).clamp(0., 1.);
        gain *= 1. + 6. * upper * self.dynamics.mix * self.feedback;
        let treble = ((self.dynamics.span_pitch(self.key) - 86.) / 5.).clamp(0., 1.)
            * self.dynamics.mix * self.feedback;
        gain *= 1. + 8. * treble;
        Some(NoiseSpec::new(self.port, self.covers.branch_base, self.comb.branch(1), gain * (1. + 7. * self.response[3].max(0.))).band(6200. - 2450. * treble, 1150. + 350. * treble))
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
    fn box_clone(&self) -> Box<dyn LipLoad> {
        Box::new(self.clone())
    }
}

// Cache the engine's vowel targets off the audio thread. The lips keep
// their seal while the tongue moves and the jaw follows part way.
const KEYS: [ArticKey; 7] = [
    ArticKey::TbX,
    ArticKey::TbY,
    ArticKey::TtX,
    ArticKey::TtY,
    ArticKey::Root,
    ArticKey::Larynx,
    ArticKey::Jaw,
];

/// Construct off the audio thread. All playing controls and rendering are allocation free.
#[derive(Clone, Debug)]
pub struct Player {
    voice: HumanVoice,
    tongue: [[f64; 7]; 3],
    vowel: f64,
    opening: f64,
    rounding: f64,
    seal: f64,
    chord: Option<Embouchure>,
    width: f64,
    curl: f64,
    hollow: f64,
    direction: Direction,
    pressure: f64,
    reverse: f64,
    until_control: usize,
    gain: f64,
    trim: f64,
    level_step: f64,
}

impl Player {
    /// Start on 4 blow, with no breath.
    pub fn new(fs: f64, body: BodyMix) -> Self {
        Self::with_tuning(fs, body, false)
    }

    /// Concert D raises both reed banks by two semitones. MIDI fingerings stay in C.
    pub fn with_tuning(fs: f64, body: BodyMix, d_harp: bool) -> Self {
        let key = Fingering::new(4, Direction::Blow).unwrap();
        let mut voice = HumanVoice::with_lip_load(fs, body.body(), oversample_for(fs), |net, mouth| {
            let (harp, radiation) = Harp::attach(net, mouth, key, d_harp);
            (Box::new(harp) as Box<dyn LipLoad>, radiation)
        });
        voice.set_source(&SourcePatch {
            voiced: Some(false),
            pressure: Some(0.),
            breathiness: Some(0.65),
            ..Default::default()
        });
        let gain = voice.output_gain;
        voice.set_gate(0.);
        let tongue = ["u", "ɑ", "i"].map(|v| {
            let targets = vowel_artic(v, body).unwrap_or_default();
            KEYS.map(|k| targets.get(k).unwrap_or_else(|| NEUTRAL.get(k)))
        });
        let mut p = Self {
            voice,
            tongue,
            vowel: 0.5,
            opening: 0.5,
            rounding: 0.5,
            seal: 0.,
            chord: None,
            width: 1.,
            curl: 0.,
            hollow: 0.,
            direction: key.direction,
            pressure: 10.,
            reverse: rate(7., fs / 16.),
            until_control: 0,
            gain,
            trim: 1.,
            level_step: rate(8., fs / 16.),
        };
        p.set_mouth(0.5);
        // Settle the tip on the new tongue before moving any air, and
        // allocate the four airway slew buffers with a positive time step.
        p.voice.artic.snap(&ArticPatch::default());
        p.voice.artic.step(0., None, 1.);
        p.voice.artic.snap(&ArticPatch::default());
        p.voice.airway.apply(&p.voice.artic.x, 0.);
        p.voice.airway.apply(&p.voice.artic.x, 64. / fs);
        p.voice.airway.net.snap_to_targets();
        p
    }
    fn harp(&mut self) -> &mut Harp {
        self.voice.airway.lip_load_mut::<Harp>().expect("harmonica at the lips")
    }
    /// Move the lips; breath is independent, so adjacent notes can share a stroke.
    /// Returns to the last simple spread after a tongue-blocked chord.
    pub fn play(&mut self, key: Fingering) {
        self.select(key);
        self.release_block();
    }

    /// Choke the closing reed in one isolated hole. Return false without
    /// disturbing the current note when the pitch has no overbend mapping.
    pub fn play_overbend(&mut self, midi: u8) -> bool {
        let Some(key) = Fingering::overbend(midi) else { return false; };
        self.play(key);
        self.harp().dynamics.over = Some((usize::from(key.direction == Direction::Draw), midi));
        true
    }

    /// Slide a single opening along a plate. Cross intervening slots in order.
    pub fn slide_to(&mut self, key: Fingering) {
        self.slide_timed(key, 0.);
    }

    /// Zero duration selects the legacy distance law.
    pub fn slide_timed(&mut self, key: Fingering, seconds:f64) {
        let harp = self.harp();
        let old = harp.key;
        let from = match harp.slide {
            Some((start, elapsed, duration)) => {
                let t = (elapsed / duration).min(1.);
                lerp(start, old.index() as f64, t*t*(3.-2.*t))
            }
            None => old.index() as f64,
        };
        self.play(key);
        let distance = (from - key.index() as f64).abs();
        if distance > 0. && old.direction == key.direction {
            let duration = if seconds.is_finite() && seconds>0. {
                seconds.clamp(0.02,0.18)
            } else { (0.028 + 0.022 * distance).min(0.145) };
            self.harp().slide = Some((from, 0., duration));
        }
    }

    /// Fractional one-based mouth position while traversing the comb.
    pub fn slide_position(&mut self) -> Option<f64> {
        let h=self.harp();
        h.slide.map(|(from,elapsed,duration)|{
            let t=(elapsed/duration).min(1.);
            1.+lerp(from,h.key.index() as f64,t*t*(3.-2.*t))
        })
    }

    /// Share one breath, direction and airway across the exposed holes. Only the lead bends.
    /// Move seal from 0 (lift) to 1 (contact) for a tongue slap without a new breath.
    /// An invalid lead leaves the current fingering unchanged.
    pub fn play_chord(&mut self, key: Fingering, shape: Embouchure, seal: f64) -> Result<(), &'static str> {
        if !shape.supports(key.hole) {
            return Err("lead hole must be exposed");
        }
        self.select(key);
        self.seal = if shape.blocked.is_some() { bound(seal, 1.) } else { 0. };
        self.chord = Some(shape);
        self.update_openings();
        self.articulate();
        Ok(())
    }

    fn update_openings(&mut self) {
        let shape = self.chord.map(|chord| chord.openings(self.seal, self.width));
        #[cfg(feature = "tongue3")]
        {
            self.harp().contact = self.chord.map(|span| (span, self.seal));
        }
        self.harp().shape = shape;
    }

    /// Enable before rendering. Use None to restore legacy width and aperture.
    #[cfg(feature = "tongue3")]
    pub fn set_surface(&mut self, surface: Option<chimera::anatomy::tongue::Tongue>) {
        self.voice.airway.tongue = surface;
        self.update_openings();
    }

    #[cfg(feature = "tongue3")]
    pub fn surface_voice(&self) -> &HumanVoice {
        &self.voice
    }

    #[cfg(feature = "tongue3")]
    pub fn openings(&mut self) -> Option<[f64; 10]> {
        self.harp().shape
    }

    fn release_block(&mut self) {
        #[cfg(feature = "tongue3")]
        { self.harp().contact = None; }
        if self.chord.take().is_some() {
            self.seal = 0.;
            self.update_openings();
            self.articulate();
        }
    }

    fn select(&mut self, mut key: Fingering) {
        key.hole = key.hole.clamp(1, 10);
        key.bend = if self.harp().posture.is_some() { 0. } else { bound(key.bend, key.max_bend()) };
        if self.harp().slide.take().is_some() { self.harp().shape = None; }
        self.harp().dynamics.over = None;
        self.direction = key.direction;
        self.harp().key = key;
    }
    /// Crossfade the port flow between the shared and individual reed responses.
    pub fn set_independence(&mut self, amount: f64) {
        self.harp().dynamics.target = bound(amount, 1.);
    }
    /// Let acoustic pressure drive the damped modes of the open reeds.
    pub fn set_tract_feedback(&mut self, amount: f64) {
        self.harp().tract = bound(amount, 1.);
    }
    /// Offline viewer snapshot. Actual articulator coordinates, flow in L/s,
    /// smoothed bend in semitones, and the two rows of reed drive envelopes.
    pub fn snapshot(&mut self) -> ([f64; 18], [[f64; 10]; 2]) {
        let a = &self.voice.artic.x;
        let mut v = [a.jaw,a.tb_x,a.tb_y,a.tt_x,a.tt_y,a.tt_curl,a.root,a.lip_ap,
            a.lip_prot,a.lip_width,a.labiodental,a.velum,a.larynx,a.lateral,a.dorsum,0.,0.,0.];
        let h = self.harp();
        v[15] = h.flow / 1000.;
        v[16] = h.reeds[h.key.index()].bend;
        v[17] = h.hand;
        (v,h.dynamics.levels())
    }
    /// Correct the combined-port turbulence estimate during multi-hole playing.
    pub fn set_jet_correction(&mut self, amount: f64) {
        self.harp().jet_correction = bound(amount, 1.);
    }
    /// Research controls: effective clearance under pressure, reed excursion,
    /// onset time and air noise. Slewed in the airway control step.
    pub fn set_reed_response(&mut self, x: [f64; 4]) {
        self.harp().target = x.map(|v| if v.is_finite() { v.clamp(-1., 1.) } else { 0. });
    }
    /// How strongly to breathe, from silence to full breath.
    pub fn set_breath(&mut self, x: f64) {
        self.voice.set_gate(bound(x, 1.));
    }
    /// Pressure at full breath in cm H2O, 0 to 16. Direction sets its sign.
    pub fn set_pressure(&mut self, pressure: f64) {
        self.pressure = bound(pressure, 16.);
    }
    /// Disables direct pitch commands. The caller supplies mouth gestures.
    pub fn set_tract_loading(&mut self, enabled: bool) {
        let h = self.harp();
        h.posture = enabled.then_some(0.);
        h.dynamics.tracking = enabled;
        if enabled { h.key.bend = 0.; }
    }
    /// Signed pressure drop, realized bend and slide intensity.
    pub fn motor_state(&mut self) -> (f64, f64, f64) {
        let h = self.harp();
        let travel = h.slide.map_or(0., |(start, elapsed, duration)| {
            let t = (elapsed / duration).min(1.);
            (start - h.key.index() as f64).abs() * 4. * t * (1. - t)
        });
        (h.pressure, h.reeds[h.key.index()].bend, travel)
    }
    /// Semitones down from the selected reed, limited to its ordinary bend range.
    pub fn set_bend(&mut self, semitones: f64) {
        if self.harp().posture.is_some() { return; }
        let key = &mut self.harp().key;
        key.bend = bound(semitones, key.max_bend());
    }
    /// Hands open at zero, cupped around the covers at one.
    pub fn set_cup(&mut self, x: f64) {
        self.harp().cup = bound(x, 1.);
    }
    /// Uncover adjacent holes. At 0.5 the next hole joins in. At 1.0 all three
    /// sound. Holes 9–10 spread downwards, the rest spread upwards.
    pub fn set_spread(&mut self, x: f64) {
        self.release_block();
        self.harp().spread = bound(x, 1.);
    }
    /// Lip opening and rounding, each from 0 to 1. At (0.5,0.5) the lips
    /// are neutral. A wide chord stretches the corners even when puckering.
    /// Use set_breath for silence, the comb keeps the lips apart.
    pub fn set_lips(&mut self, opening: f64, rounding: f64) {
        self.opening = bound(opening, 1.);
        self.rounding = bound(rounding, 1.);
        self.articulate();
    }

    /// Tongue body from "oo" through "ah" to "ee", independent of tip contact.
    pub fn set_mouth(&mut self, x: f64) {
        self.vowel = bound(x, 1.);
        self.articulate();
    }

    /// Side-to-side contact at the comb, independent of vertical pressure.
    /// 0 covers one hole pitch centered on the block, 1 the full block.
    pub fn set_tongue_width(&mut self, width: f64) {
        self.width = bound(width, 1.);
        if self.chord.is_some() {
            self.update_openings();
        }
    }

    /// Side view of the tongue. Curl lifts the blade, hollow depresses the
    /// dorsum between the tip and body. Both controls range from 0 to 1.
    pub fn set_blade(&mut self, curl: f64, hollow: f64) {
        self.curl = bound(curl, 1.);
        self.hollow = bound(hollow, 1.);
        self.articulate();
    }

    fn articulate(&mut self) {
        let span = self.chord.map_or(0., |s| f64::from(s.last - s.first) / 4.);
        let value = self.vowel * 2.;
        let i = (value as usize).min(1);
        let mut patch = ArticPatch::default()
            .with(ArticKey::LipAp, 0.83 + 0.90 * (self.opening - 0.5))
            .with(ArticKey::LipProt, NEUTRAL.lip_prot + 1.7 * (self.rounding - 0.5).max(0.))
            .with(ArticKey::LipWidth, (1. - self.rounding).max(0.86 * span))
            .with(ArticKey::Lateral, self.seal * 0.85)
            .with(ArticKey::TtCurl, self.curl)
            .with(ArticKey::Dorsum, self.hollow)
            .with(ArticKey::Velum, NEUTRAL.velum);
        for (j, k) in KEYS.iter().enumerate() {
            let v = lerp(self.tongue[i][j], self.tongue[i + 1][j], value - i as f64);
            patch = patch.with(*k, if *k == ArticKey::Jaw { lerp(0.34, v, 0.48) } else { v });
        }
        // CHIMERA's free tip follows the jaw and ignores explicit tip targets.
        // During a block move it forward and leave a path around the sides.
        if self.seal > 0. {
            patch = patch
                .with(ArticKey::TtX, lerp(NEUTRAL.tt_x, 7.18, self.seal))
                .with(ArticKey::TtY, lerp(NEUTRAL.tt_y, 7.17, self.seal));
        }
        self.voice.set_articulation(&patch, Some(self.seal == 0.));
    }
    /// Smoothed air flow in litres per second, negative for a draw.
    pub fn flow(&mut self) -> f64 {
        self.harp().flow / 1000.
    }
    /// Fill mono samples. The sign change crosses zero on an internal clock
    /// so switching from blow to draw works across arbitrary host buffers.
    pub fn render(&mut self, mut out: &mut [f32]) {
        while !out.is_empty() {
            if self.until_control == 0 {
                let target = self.pressure * self.direction.sign();
                let p = self.voice.source.pressure;
                self.voice.source.pressure = if (target - p).abs() < 1e-7 {
                    target
                } else {
                    lerp(p, target, self.reverse)
                };
                // Radiation differentiates flow. Counter most of that rise
                // across the three octaves, smoothing each change of hole.
                let a = &self.voice.artic.x;
                // Use the actual smoothed positions, not requested controls.
                let posture = (0.62 * a.tt_curl + 0.38 * a.dorsum - 0.12)
                    * (1. + 0.55 * (0.83 - a.lip_ap));
                let h=self.harp();
                if h.posture.is_some() { h.posture = Some(posture.clamp(0., 1.)); }
                let mut pitch = h.key.midi();
                if let Some((_, midi)) = h.dynamics.over {
                    pitch = f64::from(midi);
                } else if h.dynamics.mix>0. {
                    pitch=lerp(pitch,h.dynamics.span_pitch(h.key),h.dynamics.mix);
                }
                if h.posture.is_some() { pitch -= h.reeds[h.key.index()].bend; }
                let level = 0.89 * pow(2., (72. - pitch) * 0.89 / 12.);
                self.trim += self.level_step * (level - self.trim);
                self.voice.output_gain = self.gain * self.trim;
                self.until_control = 16;
            }
            let n = out.len().min(self.until_control);
            let (block, rest) = out.split_at_mut(n);
            self.voice.render(block);
            self.until_control -= n;
            out = rest;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turbulence_tracks_effective_openings_in_a_shared_port() {
        let mut p = Player::new(48000., BodyMix::MALE);
        let base = p.harp().noise().unwrap().gain;
        p.set_jet_correction(1.);
        assert_eq!(p.harp().noise().unwrap().gain, base);
        p.harp().reeds[4].aperture = 1.;
        p.harp().reeds[5].aperture = 1.;
        assert!((p.harp().noise().unwrap().gain / base - 1. / 3.).abs() < 1e-10);
        p.harp().reeds[5].aperture = 0.5;
        assert!((p.harp().noise().unwrap().gain / base - 2.25 / 6.25).abs() < 1e-10);
        p.set_jet_correction(0.);
        assert_eq!(p.harp().noise().unwrap().gain, base);
    }

    #[test]
    fn contact_width_and_seal_are_independent() {
        let span = Embouchure::new(1, 5).unwrap().block(2, 4).unwrap();
        assert_eq!(&span.openings(1., 0.)[..5], &[1., 1., 0., 1., 1.]);
        assert_eq!(&span.openings(1., 0.5)[..5], &[1., 0.5, 0., 0.5, 1.]);
        assert_eq!(&span.openings(1., 1.)[..5], &[1., 0., 0., 0., 1.]);
        assert_eq!(&span.openings(0.5, 1.)[..5], &[1., 0.5, 0.5, 0.5, 1.]);
        let high = Embouchure::new(7, 10).unwrap().block(8, 9).unwrap();
        assert_eq!(&high.openings(1., 0.)[6..], &[1., 0.5, 0.5, 1.]);
    }

    #[test]
    fn reversing_after_a_deep_draw_does_not_bend_the_blow_reed() {
        let mut p = Player::new(48000., BodyMix::MALE);
        p.play(Fingering::new(3, Direction::Draw).unwrap());
        p.set_bend(3.);
        p.set_breath(0.85);
        p.render(&mut [0.; 7200]);
        assert!(p.harp().reeds[2].bend > 2.9);
        p.play(Fingering::new(3, Direction::Blow).unwrap());
        for _ in 0..4800 {
            p.render(&mut [0.]);
            if p.harp().pressure > 0. {
                assert_eq!(p.harp().reeds[2].bend, 0.);
                return;
            }
        }
        panic!("pressure did not reverse");
    }
}

#[cfg(test)]
mod motor_test {
    use super::*;
    #[test]
    fn mouth_can_bend_without_commands_and_ignores_pitch_override() {
        let mut p = Player::new(48000., BodyMix::MALE);
        p.set_tract_loading(true);
        p.play(Fingering::from_midi(68).unwrap());
        p.set_breath(0.9);
        p.set_bend(3.);
        p.render(&mut [0.; 14400]);
        assert!(p.motor_state().1 < 0.01);
        p.set_bend(0.);
        p.set_blade(0.985, 0.93);
        p.set_lips(0.27, 0.85);
        p.render(&mut [0.; 14400]);
        assert!(p.motor_state().1 > 2.85);
        p.set_tract_loading(false);
        p.render(&mut [0.; 14400]);
        assert!(p.motor_state().1 < 0.01);
    }
}
