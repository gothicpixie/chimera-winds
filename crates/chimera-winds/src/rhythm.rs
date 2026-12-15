//! A didgeridoo player's rhythm. A drone held still is a buzz; what makes it a didgeridoo is that
//! the player never holds it still. Most beats are the tongue moving, dark to bright and back,
//! with nothing stopping the air; the belly pushes the accents, the tongue stops the air before a
//! few of them, a breath through the nose leaves the cheeks to feed the lips for a moment, and the
//! lips jump to the toot at the same place in each cell.
//!
//! The mechanisms are the ones players and the UNSW measurements describe
//! (`docs/reports/Didgeridoo sound and the mouth.md`); the sources give no timings, so the numbers
//! in [`Feel`] are set against recordings (`docs/investigation-didgeridoo-timbre.md`).
//!
//! [`Rhythm::play`] moves a [`Player`]'s breath, tongue and lips on by a step of time. Call it on
//! a fixed grid of the output's samples (every millisecond or so), not once per host block, and the
//! output stays independent of how the host blocks it. Nothing here allocates.

use crate::didgeridoo::{Player, Stop};
use chimera::math::{clamp, exp, js_max, js_min};

/// What starts a beat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// the tongue's tip lets the air go: the "d" of did-ge-ri-doo
    Tip,
    /// its back does: the "g"
    Back,
    /// a breath in through the nose: the back of the tongue shuts the throat off and the cheeks
    /// feed the lips, so the drone thins and sags until the lungs take over again
    Cheeks,
    /// the lips jump to the toot, the bore's second resonance, for most of the beat, pushed all
    /// the way through it
    Toot,
    /// nothing stops the air: the tongue's move and the belly's push are the beat
    Open,
}

/// One beat: how it starts, where the tongue moves through it (0 "oo" to 1 "ee"), how hard the
/// belly pushes it (0 to 1), and how many sixteenths it lasts.
#[derive(Clone, Copy, Debug)]
pub struct Beat {
    pub kind: Kind,
    pub from: f64,
    pub to: f64,
    pub accent: f64,
    pub sixteenths: u32,
}

const fn beat(kind: Kind, from: f64, to: f64, accent: f64, sixteenths: u32) -> Beat {
    Beat { kind, from, to, accent, sixteenths }
}

/// The pulse, in eighths: a dark beat off the tongue's tip to start the bar, pushed hard; two
/// more dark ones pushed with nothing stopping the air, three eighths and six after it (3-3-2);
/// and between them the tongue up to a bright "ee" and gliding back down.
const DOO: Beat = beat(Kind::Tip, 0.1, 0.25, 1.0, 2);
const WOH: Beat = beat(Kind::Open, 0.1, 0.25, 0.8, 2);
const EE: Beat = beat(Kind::Open, 0.95, 0.9, 0.0, 2);
const AH: Beat = beat(Kind::Open, 0.45, 0.35, 0.0, 2);
const OH: Beat = beat(Kind::Open, 0.3, 0.2, 0.0, 2);
const YA: Beat = beat(Kind::Open, 0.9, 0.5, 0.1, 2);
/// A run of sixteenths off the tip and the back of the tongue, "di-ge", leading into a push.
const DI: Beat = beat(Kind::Tip, 0.6, 0.7, 0.3, 1);
const GE: Beat = beat(Kind::Back, 0.7, 0.8, 0.2, 1);

/// Eight bars of eight eighths. The pulse is the same in every bar; the fourth has one run of
/// the tongue into its last push and the eighth has two, turning the rhythm round. No toots: a
/// player's are an ornament, and [`Kind::Toot`] is there for a rhythm that wants them.
pub const BARS: [&[Beat]; 8] = [
    &[DOO, EE, AH, WOH, EE, OH, WOH, YA],
    &[DOO, EE, AH, WOH, EE, OH, WOH, EE],
    &[DOO, EE, AH, WOH, EE, OH, WOH, YA],
    &[DOO, EE, AH, WOH, EE, DI, GE, WOH, EE],
    &[DOO, EE, AH, WOH, EE, OH, WOH, YA],
    &[DOO, EE, AH, WOH, EE, OH, WOH, EE],
    &[DOO, EE, AH, WOH, EE, OH, WOH, YA],
    &[DOO, EE, AH, WOH, EE, DI, GE, WOH, DI, GE],
];

/// How the beats are played.
#[derive(Clone, Copy, Debug)]
pub struct Feel {
    /// the breath between pushes, against the player's full breath
    pub base: f64,
    /// how long the tongue is shut before a beat (s), and the breath behind it against `base`
    pub shut: f64,
    pub dip: f64,
    /// the belly's push on a full accent, over `base`, and how quickly it passes (s)
    pub push: f64,
    pub decay: f64,
    /// how quickly the tongue follows the vowel (s)
    pub glide: f64,
    /// the cheeks' breath against `base` as they take over, how quickly they empty (s), and how far
    /// the back of the tongue shuts the throat off
    pub cheeks: f64,
    pub empty: f64,
    pub seal: f64,
    /// how much of its beat a toot lasts
    pub toot: f64,
    /// how far a beat lands off the grid (s) and how far its accent varies (a share of it)
    pub loose: f64,
    pub uneven: f64,
    /// no two times round are alike: how far the player runs ahead of the grid or behind it over
    /// a few beats (s), how far the breath drifts over a few beats (a share of `base`), how far a
    /// beat's push is off whatever its accent (a share of `push`), and how far the tongue misses
    /// a beat's vowel (of the tongue's whole range)
    pub rush: f64,
    pub drift: f64,
    pub sway: f64,
    pub wander: f64,
}

/// Set by ear, in small steps from a groove a listener called good
/// (`docs/investigation-didgeridoo-timbre.md`, "Fourth pass"). A faster, looser playing
/// transcribed from a recording sputtered.
pub const FEEL: Feel = Feel { base: 0.6, shut: 0.035, dip: 0.3, push: 0.8, decay: 0.12, glide: 0.06, cheeks: 0.75, empty: 0.25, seal: 0.6, toot: 0.8, loose: 0.008, uneven: 0.3, rush: 0.0, drift: 0.03, sway: 0.05, wander: 0.04 };

/// A rhythm being played.
#[derive(Clone, Debug)]
pub struct Rhythm {
    bars: &'static [&'static [Beat]],
    pub feel: Feel,
    /// quarter notes a minute
    pub bpm: f64,
    /// the beat now: its bar, its place in the bar, the time since it began (s), how long it
    /// lasts (s) and its accent, both as this playing of it has them
    bar: usize,
    at: usize,
    since: f64,
    length: f64,
    accent: f64,
    /// how far off the grid this beat began (s), so the next lands by its own amount, not theirs added
    late: f64,
    mouth: f64,
    /// this playing of the beat: where the tongue starts and ends, and the slow parts of the
    /// player's unevenness (ahead or behind, −1 to 1, and the breath's drift, −1 to 1)
    from: f64,
    to: f64,
    ahead: f64,
    drifted: f64,
    seed: u64,
}

impl Rhythm {
    pub fn new(bars: &'static [&'static [Beat]], bpm: f64) -> Self {
        assert!(!bars.is_empty() && bars.iter().all(|b| !b.is_empty() && b.iter().all(|x| x.sixteenths > 0)), "a rhythm needs beats, each a sixteenth or longer");
        let mut r = Rhythm { bars, feel: FEEL, bpm, bar: 0, at: 0, since: 0.0, length: 0.0, accent: 0.0, late: 0.0, mouth: 0.3, from: 0.3, to: 0.3, ahead: 0.0, drifted: 0.0, seed: SEED };
        r.restart();
        r
    }

    /// Back to the first beat, as a player starts: the same every time.
    pub fn restart(&mut self) {
        (self.bar, self.at, self.since, self.late, self.seed) = (0, 0, 0.0, 0.0, SEED);
        (self.ahead, self.drifted) = (0.0, 0.0);
        self.mouth = self.bars[0][0].from;
        self.begin();
    }

    /// −1 to 1, the same run every time.
    fn chance(&mut self) -> f64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 11) as f64 / (1u64 << 52) as f64 - 1.0
    }

    fn sixteenth(&self) -> f64 {
        15.0 / js_max(self.bpm, 1.0)
    }

    fn now(&self) -> Beat {
        self.bars[self.bar][self.at]
    }

    fn next(&self) -> Beat {
        let bar = self.bars[self.bar];
        if self.at + 1 < bar.len() { bar[self.at + 1] } else { self.bars[(self.bar + 1) % self.bars.len()][0] }
    }

    /// Give the beat now its length, accent and vowel, as this time round has them.
    fn begin(&mut self) {
        let (b, f) = (self.now(), self.feel);
        // the slow parts move a little each beat and settle over about six
        self.ahead += SLOW * (self.chance() - self.ahead);
        self.drifted += SLOW * (self.chance() - self.drifted);
        // against the grid, not the beat before: the unevenness never adds up
        let late = f.loose * self.chance() + f.rush * SLOW_SPAN * self.ahead;
        self.length = js_max(b.sixteenths as f64 * self.sixteenth() + late - self.late, 0.5 * self.sixteenth());
        self.late = late;
        self.accent = b.accent * (1.0 + f.uneven * self.chance()) + f.sway * self.chance();
        let miss = f.wander * self.chance();
        (self.from, self.to) = (clamp(b.from + miss, 0.0, 1.0), clamp(b.to + miss + 0.5 * f.wander * self.chance(), 0.0, 1.0));
    }

    /// Play `dt` seconds more of the rhythm on a player, at a loudness (the breath: 1 is full).
    pub fn play(&mut self, p: &mut Player, loudness: f64, dt: f64) {
        self.since += dt;
        while self.since >= self.length {
            self.since -= self.length;
            self.at += 1;
            if self.at == self.bars[self.bar].len() {
                (self.bar, self.at) = ((self.bar + 1) % self.bars.len(), 0);
            }
            self.begin();
        }
        let (f, b, next) = (self.feel, self.now(), self.next());
        // the tongue shuts just before a beat that starts with a stop
        let shutting = matches!(next.kind, Kind::Tip | Kind::Back) && self.since >= self.length - f.shut;
        let tooting = b.kind == Kind::Toot && self.since < f.toot * self.length;
        let base = f.base * (1.0 + f.drift * SLOW_SPAN * self.drifted);
        let breath = if shutting {
            base * f.dip
        } else if b.kind == Kind::Cheeks {
            base * f.cheeks * exp(-self.since / f.empty)
        } else if tooting {
            base + f.push * self.accent
        } else {
            base + f.push * self.accent * exp(-self.since / f.decay)
        };
        let vowel = if shutting { next.from } else { self.from + (self.to - self.from) * js_min(self.since / self.length, 1.0) };
        self.mouth += (vowel - self.mouth) * (1.0 - exp(-dt / f.glide));
        p.set_mouth(self.mouth);
        p.set_breath(clamp(loudness, 0.0, 1.5) * breath);
        match (shutting, b.kind) {
            (true, _) => p.set_stop(if next.kind == Kind::Back { Stop::Back } else { Stop::Tip }, 1.0),
            (false, Kind::Cheeks) => p.set_stop(Stop::Back, f.seal),
            _ => p.set_stop(Stop::Tip, 0.0),
        }
        p.set_toot(if tooting && !shutting { 1.0 } else { 0.0 });
    }
}

const SEED: u64 = 0x2545_F491_4F6C_DD1D;
/// How far the slow parts of the unevenness move toward a new chance each beat, and what brings
/// their spread back to a chance's own (a value smoothed this much wanders a third as far).
const SLOW: f64 = 0.15;
const SLOW_SPAN: f64 = 3.0;

#[cfg(test)]
mod tests {
    use super::*;
    use chimera::anatomy::human::BodyMix;

    #[test]
    fn the_unevenness_never_adds_up() {
        // every time round, the first beat lands within the player's looseness of where the grid
        // has it, however many times round that is
        let mut p = Player::new(48000.0, BodyMix::MALE);
        let mut r = Rhythm::new(&BARS, 104.0);
        let round = BARS.len() as f64 * 16.0 * r.sixteenth();
        let reach = r.feel.loose + r.feel.rush * SLOW_SPAN + 0.002;
        let (mut t, mut rounds, mut was) = (0.0, 0, (0, 0));
        while rounds < 40 {
            r.play(&mut p, 1.0, 0.001);
            t += 0.001;
            if (r.bar, r.at) == (0, 0) && was != (0, 0) {
                rounds += 1;
                let off = t - rounds as f64 * round;
                assert!(off.abs() < reach, "round {rounds} begins {:.1} ms off the grid", off * 1000.0);
            }
            was = (r.bar, r.at);
        }
    }

    #[test]
    fn no_two_times_round_are_alike() {
        // the same beat of the same bar, eight bars apart, is pushed and voiced differently
        let mut p = Player::new(48000.0, BodyMix::MALE);
        let mut r = Rhythm::new(&BARS, 104.0);
        let (mut first, mut second) = (Vec::new(), Vec::new());
        let mut was = (9, 9);
        while second.len() < 16 {
            r.play(&mut p, 1.0, 0.001);
            if (r.bar, r.at) != was && r.bar == 0 {
                if first.len() < 16 { first.push((r.accent, r.from)) } else { second.push((r.accent, r.from)) }
            }
            was = (r.bar, r.at);
        }
        let apart = first.iter().zip(&second).filter(|(a, b)| (a.0 - b.0).abs() > 0.02 || (a.1 - b.1).abs() > 0.02).count();
        assert!(apart >= 12, "{apart} of the first bar's 16 beats differ the second time round");
    }
}
