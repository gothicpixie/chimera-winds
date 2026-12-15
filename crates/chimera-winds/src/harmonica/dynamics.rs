//! Two distinct moving tongues per hole. All twenty feed the existing
//! airway port. This is a reduced model, with prescribed bending and
//! separate damped modes for vibration transmitted through the plates.
use super::{Flow, TAU, pow, rate, sin, slot, sqrt, tiny};

#[derive(Clone, Copy, Debug)]
struct Tuning {
    pitch: f64,
    attack: f64,
    release: f64,
    threshold: f64,
    rot: [f64; 2],
    loss: f64,
    upper: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Tongue {
    phase: f64,
    loading: f64,
    strength: f64,
    x: f64,
    v: f64,
    motion: f64,
    locked: f64,
    coupling: f64,
}

impl Tongue {
    fn advance(&mut self, cfg: Tuning, target: f64, pull: f64, force: f64, onset: f64, dt: f64) {
        let follow = if target > self.strength {
            cfg.attack / (1. + 0.65 * onset)
        } else {
            cfg.release
        };
        self.strength += follow * (target - self.strength);
        if self.strength < 1e-10 {
            self.strength = 0.;
        }
        // A damped oscillator driven by the other tongues' previous
        // motion. Excitation and losses both scale with the sample period.
        let [c, s] = cfg.rot;
        let x = self.x * c + self.v * s;
        self.v = self.v * c - self.x * s + cfg.loss * force;
        self.x = x;
        tiny(&mut self.x);
        tiny(&mut self.v);
        self.motion = self.x;
        if self.strength > 0. {
            let hz = cfg.pitch * pull * (1. + 0.0034 * (1.19 - self.strength));
            // The force component in phase with displacement changes
            // the instantaneous phase rate. Limit detuning under transients.
            let shift = -0.012 * cfg.upper * force.clamp(-1., 1.) * sin(TAU * self.phase);
            self.phase = (self.phase + hz * (1. + shift) * dt).fract();
            self.motion += self.strength * sin(TAU * self.phase);
        }
    }
}

#[derive(Clone, Debug)]
pub(super) struct Dynamics {
    tuning: [[Tuning; 10]; 2],
    tongues: [[Tongue; 10]; 2],
    open: [f64; 10],
    // Only actual lip travel can brush adjacent slots.
    lip: [f64; 10],
    pub(super) tracking: bool,
    pub(super) over: Option<(usize, u8)>,
    fresh: bool,
    load: f64,
    displ: f64,
    dt: f64,
    open_rate: f64,
    close_rate: f64,
    load_rate: f64,
    mix_rate: f64,
    pub(super) target: f64,
    pub(super) mix: f64,
}

impl Dynamics {
    pub(super) fn new(fs: f64, pitches: [[f64; 10]; 2]) -> Self {
        // Small fixed offsets in cents, chosen as a playable temperament.
        // These and the response times are design values, not measurements.
        let cents = [
            [1., -6.2, 2.8, -1.1, -5.1, 1.4, 1.7, -4., 2.3, -0.8],
            [-1.7, 1.2, -5.4, 1.6, -2.1, 3.4, -4.2, -0.7, 1.8, 2.2],
        ];
        let tuning = std::array::from_fn(|p| {
            std::array::from_fn(|i| {
                let pitch = pitches[p][i] * pow(2., cents[p][i] / 1200.);
                let mass = sqrt(440. / pitch);
                let variation = 1. + 0.08 * (((i * 7 + p * 3) % 5) as f64 - 2.);
                let loss = rate(18. * mass * variation, fs);
                let a = TAU * pitch / fs;
                Tuning {
                    pitch,
                    upper: ((pitch - 660.) / 640.).clamp(0., 1.),
                    attack: rate((5. + 17. * mass) * variation, fs),
                    release: rate((7. + 21. * mass) / variation, fs),
                    threshold: 230. * variation / mass,
                    loss,
                    rot: [(1. - loss) * sin(a + TAU / 4.), (1. - loss) * sin(a)],
                }
            })
        });
        let open = [0.; 10];
        Self {
            tuning,
            tongues: [[Tongue::default(); 10]; 2],
            open,
            lip: open,
            tracking: false,
            over: None,
            fresh: true,
            load: 0.,
            displ: 0.,
            dt: 1. / fs,
            open_rate: rate(4., fs),
            close_rate: rate(12., fs),
            load_rate: rate(17., fs),
            mix_rate: rate(12., fs),
            target: 0.,
            mix: 0.,
        }
    }

    /// Previous trim followed the last key. A split octave then jumped
    /// nearly 6 dB when the upper key changed. Follow the open span instead.
    pub(super) fn span_pitch(&self, key: super::Fingering) -> f64 {
        let mut count = 0.;
        let mut sum = 0.;
        for (i, &weight) in self.open.iter().enumerate() {
            let pitch = if i == key.index() {
                key.midi()
            } else {
                key.direction.pitches()[i] as f64
            };
            sum += weight * pitch;
            count += weight;
        }
        if count > 0.001 {
            sum / count
        } else {
            key.midi()
        }
    }

    pub(super) fn levels(&self) -> [[f64; 10]; 2] {
        self.tongues.map(|row| row.map(|u| u.strength))
    }

    pub(super) fn advance(
        &mut self,
        mut weights: [f64; 10],
        pressure: f64,
        lead: usize,
        bend: f64,
        share: f64,
        response: [f64; 4],
        single: bool,
        sliding: bool,
        acoustic: f64,
    ) -> Flow {
        let goal = if self.over.is_some() { 1. } else { self.target };
        self.mix += self.mix_rate * (goal - self.mix);
        if (self.mix - goal).abs() < 1e-9 {
            self.mix = goal;
            if self.mix == 0. {
                self.tongues = [[Tongue::default(); 10]; 2];
                self.fresh = true;
                self.load = 0.;
                self.displ = 0.;
                return Flow {
                    area: 0.,
                    swept: 0.,
                };
            }
        }
        let plate = usize::from(pressure < 0.);
        let [gap, travel, onset, _] = response;
        if self.fresh {
            self.open = weights;
            self.lip = weights;
            self.fresh = false;
        }
        // A lip edge brushing the next hole is transient. Never uncover a
        // blocked hole, or add a note to a deliberate spread or chord.
        let previous = self.lip;
        for (lip, w) in self.lip.iter_mut().zip(weights) {
            *lip += (w - *lip) * self.open_rate;
        }
        if sliding {
            // A wider seal crosses a slot before the centre reaches it.
            let exact = weights;
            for i in 0..10 {
                if exact[i] == 0. { continue; }
                let movement = (exact[i] - previous[i]).abs();
                if i > 0 {
                    weights[i - 1] = (weights[i - 1] + movement * 0.62).min(1.);
                }
                if i < 9 {
                    weights[i + 1] = (weights[i + 1] + movement * 0.62).min(1.);
                }
            }
        } else if single && self.over.is_none() {
            let edge = (1. - self.open[lead]).max(0.) * 0.26;
            if lead > 0 {
                weights[lead - 1] = edge * 0.7;
            }
            if lead < 9 {
                weights[lead + 1] = edge;
            }
        }
        // During a moving seal, closing slots lose access to the
        // common air supply quickly. Their tongues can still ring.
        let moving = sliding && self.tracking;
        let mut demand = 0.;
        for (a, w) in self.open.iter_mut().zip(weights) {
            *a += (w - *a)
                * if w > *a {
                    self.open_rate
                } else {
                    if moving { self.open_rate } else { self.close_rate }
                };
            if *a < 1e-9 {
                *a = 0.;
            }
            demand += *a;
        }
        self.load += ((demand - 1.).max(0.) - self.load) * self.load_rate;
        // Finite available flow at the lips, in addition to the pressure
        // already solved by the airway. Do not divide the note frequencies.
        let supply = pressure.abs() / (1. + 0.17 * self.load);
        let old = self.tongues.map(|row| row.map(|u| u.motion));
        let mut area = 0.;
        let mut displacement = 0.;
        for i in 0..10 {
            let opening = self.open[i];
            let active = i == lead;
            let over = active && self.over.is_some_and(|(breath, _)| breath == plate);
            let amount = if active { share } else { 0. };
            let pull = if active && bend > 1e-7 {
                pow(2., -bend / 12.)
            } else {
                1.
            };
            for p in 0..2 {
                let mut t = self.tuning[p][i];
                // A reed entering an established stream starts with
                // pressure already available at the comb.
                if moving && weights[i] > 0. {
                    t.attack = (t.attack * 2.4).min(1.);
                }
                let u = &mut self.tongues[p][i];
                // AC pressure across the slot excites opposite plates in opposite directions.
                let sign = if p == 0 { 1. } else { -1. };
                // Pressure-loaded pair. Both tongues see the same previous
                // sample, with stronger transfer during a choke or bend.
                let transfer = 0.13 + 0.10 * amount + if over { 0.12 } else { 0. };
                let mut force = transfer * old[1 - p][i] + sign * opening * acoustic;
                if i > 0 {
                    force += 0.16 * old[p][i - 1];
                }
                if i < 9 {
                    force += 0.16 * old[p][i + 1];
                }
                if opening == 0. && u.strength == 0. && force.abs() + u.x.abs() + u.v.abs() < 1e-9 {
                    u.loading = 0.;
                    u.motion = 0.;
                    u.x = 0.;
                    u.v = 0.;
                    u.locked = 0.;
                    u.coupling = 0.;
                    continue;
                }
                // Quench the normal closing tongue. The opening tongue
                // needs extra pressure to speak. Approximate the extra
                // stiffness of the air load with a saturating pressure law.
                // The asymptote is calibrated for a semitone near normal
                // playing pressure. This remains a commanded choke.
                let sounding = if over { 1 - plate } else { plate };
                let threshold = t.threshold * if over { 2.4 } else { 1. };
                let target = if p == sounding && opening > 0. {
                    let drive = ((supply - threshold) / 7100.).clamp(0., 1.8);
                    1.29 * sqrt(drive * opening) * (1. + 0.32 * travel)
                } else {
                    0.
                };
                let load = if over && p == sounding {
                    let excess = (supply - threshold).max(0.);
                    0.142 * excess / (excess + 800.)
                } else { 0. };
                u.loading += self.open_rate * (load - u.loading);
                if u.loading < 1e-9 { u.loading = 0.; }
                u.advance(
                    t,
                    target,
                    sqrt(1. + u.loading) * if p == plate { pull } else { 1. },
                    force,
                    onset,
                    self.dt,
                );
            }
            // Each tongue retains the bend-induced motion as pressure
            // reverses. Release the old coupling instead of flipping the
            // sign of an active piston at the zero crossing.
            let mut motion = [0.; 2];
            for p in 0..2 {
                let u = &mut self.tongues[p][i];
                u.coupling +=
                    self.open_rate * ((if p == plate { amount } else { 0. }) - u.coupling);
                let swing = 1. + 0.28 * sin(u.coupling * TAU * 0.5);
                u.locked =
                    swing * (0.05 + 0.89 * u.coupling) * u.strength * sin(TAU * u.phase + 0.42);
                motion[p] = u.motion * swing * (1. - 0.85 * u.coupling);
            }
            let blow = motion[0] - self.tongues[1][i].locked;
            let draw = motion[1] - self.tongues[0][i].locked;
            let clearance = 1. + 0.48 * gap;
            // Reduce the resting gap along with tongue length. Crossing
            // the plate twice per cycle still modulates the open area
            // when the player eases pressure at the top of the range.
            let b_gap = 0.62 * clearance * (1. - 0.48 * self.tuning[0][i].upper);
            let d_gap = 0.52 * clearance * (1. - 0.48 * self.tuning[1][i].upper);
            area += opening
                * (0.0016 + 0.017 * (slot(blow, b_gap) + slot(draw, d_gap)));
            // Short treble tongues sweep less volume. Let slot flow
            // contribute more relative to the differentiated piston signal.
            let b = blow * (1. - 0.36 * self.tuning[0][i].upper);
            let d = draw * (1. - 0.36 * self.tuning[1][i].upper);
            displacement += (0.15 + 0.85 * opening) * 0.0021 * (b - d);
        }
        let swept = (displacement - self.displ) / self.dt;
        self.displ = displacement;
        Flow { area, swept }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bank() -> Dynamics {
        let pitches = [super::super::BLOW, super::super::DRAW]
            .map(|row| row.map(|m| 440. * pow(2., (m as f64 - 69.) / 12.)));
        let mut d = Dynamics::new(96000., pitches);
        d.target = 1.;
        d
    }

    fn run(d: &mut Dynamics, notes: &[usize], pressure: f64, steps: usize) {
        let mut w = [0.; 10];
        for &i in notes {
            w[i] = 1.;
        }
        for _ in 0..steps {
            let f = d.advance(w, pressure, 0, 0., 0., [0.; 4], false, false, 0.);
            assert!(f.area.is_finite() && f.swept.is_finite());
        }
    }

    #[test]
    fn split_keeps_blocked_hole_passive() {
        let mut d = bank();
        run(&mut d, &[0, 3], -5600., 16000);
        assert_eq!(d.open[1], 0.);
        for t in [d.tongues[1][1], d.tongues[0][0]] {
            assert_eq!(t.strength, 0.);
            assert!(t.x.abs() + t.v.abs() > 1e-8);
        }
        assert!(d.tongues[1][3].strength > 0.8);
    }

    #[test]
    fn staggered_attack_competition_and_release() {
        let mut d = bank();
        run(&mut d, &[0], 5600., 16000);
        let solo = d.tongues[0][0].strength;
        run(&mut d, &[0, 1, 2], 5600., 480);
        assert!(d.tongues[0][1].strength > 0. && d.tongues[0][1].strength < solo / 2.);
        run(&mut d, &[0, 1, 2], 5600., 16000);
        assert!(d.tongues[0][0].strength < solo * 0.95);
        run(&mut d, &[0], 5600., 1500);
        assert!(d.tongues[0][1].strength > 0.1);
        run(&mut d, &[0], 0., 96000);
        assert!(
            d.tongues
                .iter()
                .flatten()
                .all(|t| t.strength + t.x.abs() + t.v.abs() < 1e-7)
        );
    }

    #[test]
    fn bypass_discards_old_motion() {
        let mut d = bank();
        run(&mut d, &[0], 5600., 8000);
        d.target = 0.;
        run(&mut d, &[0], 5600., 30000);
        assert_eq!(d.mix, 0.);
        assert!(d.fresh);
        d.target = 1.;
        run(&mut d, &[3], 0., 1);
        assert_eq!(d.open[0], 0.);
        assert_eq!(d.displ, 0.);
    }
}

#[test]
fn acoustic_drive_reaches_open_reeds_on_opposing_plates() {
    let mut d = Dynamics::new(96000., [[440.; 10]; 2]);
    d.target = 1.;
    let mut w = [0.; 10];
    w[1] = 1.;
    d.advance(w, 5000., 1, 0., 0., [0.; 4], true, false, 0.4);
    assert!(d.tongues[0][1].v > 0.);
    assert!(d.tongues[1][1].v < 0.);
    assert_eq!(d.tongues[0][0].v, 0.);
}

#[cfg(test)]
mod over_tests {
    use super::*;

    #[test]
    fn shaking_two_slots_never_drives_distant_reeds() {
        let mut bank = Dynamics::new(48000., [[440.; 10]; 2]);
        bank.target = 1.;
        for i in 0..24000 {
            let mut w = [0.; 10];
            w[3] = 0.5 + 0.5 * sin(TAU * i as f64 / 3600.);
            w[4] = 1. - w[3];
            bank.advance(w, -5200., 3, 0., 0., [0.; 4], false, true, 0.);
        }
        for (i, &x) in bank.levels()[1].iter().enumerate() {
            if !(2..=5).contains(&i) { assert_eq!(x, 0.); }
        }
    }
}

#[cfg(test)]
mod loading_tests {
    use super::*;

    #[test]
    fn overdraw_load_follows_pressure_and_relaxes() {
        for fs in [44100., 48000., 96000.] {
            let mut bank = Dynamics::new(fs, [[1400.; 10]; 2]);
            bank.over = Some((1, 92));
            bank.target = 1.;
            let mut weights = [0.; 10];
            weights[8] = 1.;
            let mut settle = |pressure, over| {
                bank.over = over;
                for _ in 0..(fs * 0.12) as usize {
                    let flow = bank.advance(weights, pressure, 8, 0., 0., [0.; 4], true, false, 0.);
                    assert!(flow.area.is_finite() && flow.swept.is_finite());
                }
                bank.tongues[0][8].loading
            };
            let low = settle(-2600., Some((1, 92)));
            let high = settle(-7500., Some((1, 92)));
            assert!(0. < low && low < high && high < 0.142);
            assert_eq!(settle(-7500., None), 0.);
        }
    }
}
