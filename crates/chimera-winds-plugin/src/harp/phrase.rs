//! Causal MIDI phrasing. Work in device samples so host buffer boundaries
//! cannot move a breath, tongue gesture or chord decision.
use super::Key;
use std::f64::consts::TAU;

pub(super) struct Phrase {
    pub fs: f64,
    pub age: usize,
    pub pending: usize,
    pub until: usize,
    pub cup: f64,
    pub mouth: f64,
    stroke: usize,
    interval: f64,
    accent: f64,
    scoop: f64,
    phase: f64,
    drift: f64,
    seed: u32,
    pub transition: bool,
}
pub(super) struct Motion {
    pub push: f64,
    pub tongue: f64,
    pub cup: f64,
    pub dip: f64,
}

impl Phrase {
    pub fn new(fs: f64, cup: f64, mouth: f64) -> Self {
        Self {
            fs,
            age: 0,
            pending: 0,
            until: 0,
            cup,
            mouth,
            stroke: 0,
            interval: 0.24,
            accent: 0.,
            scoop: 0.,
            phase: 0.,
            drift: 0.,
            seed: 1234567,
            transition: false,
        }
    }
    pub fn begin(&mut self, key: Key, previous: Option<Key>, same_air: bool, maybe_chord: bool) {
        let dt = self.age as f64 / self.fs;
        let together = dt < 0.018;
        if (0.065..0.85).contains(&dt) && previous.is_some() {
            self.interval += 0.42 * (dt - self.interval);
        }
        // A rolled onset gets a short chance to resolve as legato. Start
        // moving immediately. Simultaneous grips speak on the event sample.
        self.pending = if maybe_chord && same_air && !together {
            ((0.22 * self.interval).clamp(0.036, 0.065) * self.fs).round() as usize
        } else {
            0
        };
        if !same_air {
            self.stroke = 0;
            if previous.is_none() {
                self.phase = 0.;
                self.interval = 0.24;
            }
        }
        self.transition = same_air && !together;
        self.accent = if self.transition {
            0.06 + 0.42 * (key.velocity - previous.unwrap().velocity).max(0.)
        } else {
            0.20
        };
        self.scoop = if same_air {
            0.
        } else {
            0.30 * (1.12 - key.velocity * 0.44)
        };
        self.age = 0;
        self.until = 0;
    }
    // Reuse the causal breath drift as a take selector. No clock seeding.
    pub(super) fn attack_style(&self) -> f64 {
        (self.drift * 4. + (self.interval-0.24)*0.8).clamp(-0.85,0.85)
    }
    pub fn advance(&mut self, n: usize) {
        self.stroke = self.stroke.saturating_add(n);
        self.age = self.age.saturating_add(n);
        self.until -= n;
    }
    pub fn motion(&mut self, amount: f64, bridge: usize, release: usize, midi: u8) -> Motion {
        let t = self.age as f64 / self.fs;
        let breath = self.stroke as f64 / self.fs;
        self.until = (self.fs * 0.002).round().max(1.) as usize;
        // Breath speed changes continuously through notes on the same plate.
        let rate = 4.65 + 0.42 * (TAU * 0.71 * breath).sin();
        self.phase = (self.phase + TAU * rate * self.until as f64 / self.fs) % TAU;
        let held = ((t - 0.19) / 0.23).clamp(0., 1.);
        let pulse = self.phase.sin() * held;
        // Let the breath pulse continue while a held treble reed stays steady.
        let upper = ((f64::from(midi) - 82.) / 9.).clamp(0., 1.);
        let sustain = ((t - 0.34) / 0.12).clamp(0., 1.);
        let depth = 0.056 * (1. - 0.80 * upper * sustain);
        let rise = 1. - (-breath / 0.022).exp();
        let push = self.accent * (t / 0.065) * (1. - t / 0.065).exp();
        let settle = 1. - (-breath / 0.43).exp();
        let join = if self.transition {
            (-t / 0.028).exp()
        } else {
            0.
        };
        let end = if bridge == 0 {
            0.
        } else {
            1. - bridge as f64 / release as f64
        };
        let change = -0.06 - 0.53 * (1. - rise) + push - 0.13 * settle + 0.13 * pulse
            - 0.09 * join
            - 0.32 * end;
        Motion {
            push: 1. + amount * change,
            tongue: (self.mouth
                + amount * (0.17 * (-breath / 0.086).exp() - 0.09 * settle + 0.055 * pulse))
                .clamp(0., 1.),
            cup: (self.cup + amount * (0.14 * settle + 0.12 * pulse) * (1. - self.cup))
                .clamp(0., 1.),
            dip: amount * (self.scoop * (-t / 0.048).exp() + depth * (held - pulse)),
        }
    }
}

impl Phrase {
    // Advance only at the gesture clock. A slow fluctuation in breath also
    // moves the lips and dorsum, so held keys share a single gesture.
    pub fn shape(
        &mut self,
        player: &mut super::Player,
        g: &mut Motion,
        key: Key,
        bend: f64,
        chord: bool,
        amount: f64,
    ) {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let drive = self.seed as f64 / u32::MAX as f64 * 2. - 1.;
        self.drift += 0.036 * (drive - self.drift);
        let drift = (self.drift * 5.).clamp(-1., 1.);
        let high = ((key.midi as f64 - 62.) / 15.).clamp(0., 1.);
        let bent = (bend.max(0.) + if chord { 0. } else { g.dip }).min(1.);
        let t = self.age as f64 / self.fs;
        let stroke = self.stroke as f64 / self.fs;
        let tongue = (-stroke / 0.055).exp()
            + if self.transition && !chord {
                0.35 * (-t / 0.025).exp()
            } else {
                0.
            };
        let round = (0.16 + 0.14 * high + 0.09 * bent - 0.11 * tongue + 0.045 * drift) * amount;
        let aperture = (0.5
            + amount
                * (if chord { 0.12 } else { -0.07 } - 0.15 * tongue - 0.08 * bent + 0.05 * drift))
            .clamp(0.1, 0.9);
        player.set_lips(aperture, 0.5 + round);
        player.set_blade(
            amount * (0.48 * tongue + 0.15 * bent),
            amount * (0.12 + 0.37 * bent + 0.07 * drift),
        );
        g.tongue = (g.tongue + amount * (0.12 * tongue - 0.15 * high - 0.17 * bent + 0.07 * drift))
            .clamp(0., 1.);
        // Ease into the treble with a smaller pressure impulse. Keep
        // the player's fully open and closed hand positions available.
        let treble = ((key.midi as f64 - 78.) / 12.).clamp(0., 1.) * amount;
        let shade = 0.85 * treble * (1. - (-t / 0.04).exp());
        g.cup += shade * g.cup * (1. - g.cup);
        g.push *= 1. - treble * (0.28 + 0.24 * (-t / 0.035).exp());
        g.push *= 1. + amount * (0.062 * drift - 0.12 * tongue - 0.05 * high);
    }
}

#[test]
fn treble_settles_only_on_long_holds_and_keeps_breath_motion() {
    let sample = |ms, midi| {
        let mut phrase = Phrase::new(48000., 0.4, 0.2);
        phrase.age = ms * 48usize;
        phrase.motion(1., 0, 1, midi)
    };
    assert_eq!(sample(330, 93).dip, sample(330, 72).dip);
    let low = sample(600, 72);
    let high = sample(600, 93);
    assert!(low.dip > 0. && (high.dip / low.dip - 0.2).abs() < 1e-9);
    assert_eq!((high.cup, high.push, high.tongue), (low.cup, low.push, low.tongue));
}
