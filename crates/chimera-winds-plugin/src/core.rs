//! The plugin's instrument without the host: MIDI in, the didgeridoo's samples out. `lib.rs` splits
//! each of the host's blocks at its events and hands them here, so the tests play it directly.
//!
//! It is a mono instrument. A key cuts the bore for its note and starts the breath at its
//! velocity; a key pressed while another is held slides the bore to it without a new breath, and
//! letting go slides back to the key still held. The sustain pedal keeps the breath going after
//! the keys are up. The breath controller (CC 2) and expression (CC 11) scale the breath, and
//! aftertouch pushes it harder. The mod wheel tightens the lips into the toot past halfway,
//! CC 74 moves the tongue, and the pitch wheel bends the bore.
//!
//! With the rhythm on, a held key is played as a player plays a drone (`chimera_winds::rhythm`):
//! the tongue, the belly and the breath through the nose make its beats, from the top with each
//! phrase, and the keys and controllers set its note and how hard it is blown. The mod wheel and
//! the Toot parameter still hold the toot; the tongue is the rhythm's.

use chimera::anatomy::human::BodyMix;
use chimera::math::{clamp, js_min, lerp, pow};
use chimera_winds::didgeridoo::{PRESSURE, Player, Stop};
use chimera_winds::rhythm::{BARS, Rhythm};

/// The lowest device sample rate the plugin plays at (Hz); below it, silence. The instrument holds
/// its drone from 16 kHz up (`chimera-winds`' `tests/realtime.rs`).
pub const MIN_SAMPLE_RATE: f64 = 16000.0;
/// The breath a phrase's softest and hardest notes start, against full breath. The lips stop
/// buzzing below about 0.45.
const VELOCITY_BREATH: (f64, f64) = (0.55, 1.0);
/// Full aftertouch raises the breath by this fraction.
const PRESSURE_DEPTH: f64 = 0.4;
/// The most lung pressure the controllers push the breath to (cmH₂O).
pub const BREATH_MAX: f64 = 22.0;
/// A note that starts a phrase moves the bore this quickly (s): a jump, not a slide.
const JUMP: f64 = 0.005;
/// The mod wheel tightens the lips into the toot as it passes the first going up, and lets them
/// go as it passes the second going down. Lips between relaxed and tight bend the drone, so the
/// wheel switches between the two.
const TOOT_ON: f32 = 0.55;
const TOOT_OFF: f32 = 0.45;
/// Once the breath has stopped and the output has stayed below this for [`QUIET`] seconds, the
/// instrument sleeps (renders nothing) until the next note.
const SILENT: f32 = 1e-5;
const QUIET: f64 = 0.25;
/// A new player starts in the engine's neutral posture and moves to the mouthpiece's, a stir about
/// 74 dB down that dies away over about 200 ms. It settles before the host hears it, until its output
/// is below this, for up to [`SETTLE`] seconds.
const SETTLED: f32 = 1e-7;
const SETTLE: f64 = 0.5;
/// A note's drone moves by octaves into the bore's range when it lies further outside than this
/// (cents); nearer, the bore stops at its end.
const FOLD_MARGIN: f64 = 50.0;
/// A VST3 host that sends every parameter again when it starts the plugin also sends the VST3
/// wrapper's MIDI controller parameters, which all rest at zero: the pitch wheel fully down, the
/// breath and expression off. This many different controllers in one block is that and not a
/// performance, so the controllers go back to rest and the block's later ones are ignored.
const FLOOD: u32 = 32;

/// The rhythm's tempo until a host or the Tempo parameter says otherwise (quarter notes a minute):
/// the recorded player's its feel is set against.
pub const TEMPO: f32 = 104.0;
/// The rhythm moves the breath, the tongue and the lips this often (s), on its own count of the
/// samples since the phrase began, so the output doesn't depend on the host's blocks.
const RHYTHM_STEP: f64 = 0.001;

/// What the host's events tell the instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    NoteOn { note: u8, velocity: f32 },
    NoteOff { note: u8 },
    /// every note off at once: all notes off, all sound off, a choke
    AllOff,
    /// the pitch wheel, 0 to 1, at rest at 0.5
    Bend(f32),
    /// channel pressure (aftertouch), 0 to 1
    Pressure(f32),
    /// a MIDI controller, 0 to 1
    Control { cc: u8, value: f32 },
}

/// The host parameters' values for a block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// lung pressure at full breath (cmH₂O)
    pub breath: f32,
    /// the tongue: 0 an "oo", through "o", "ah" and "e", to 1 an "ee"
    pub mouth: f32,
    /// lips tightened to the bore's second resonance
    pub toot: bool,
    /// how long a slide between held notes takes (s, a time constant)
    pub glide: f32,
    /// the pitch wheel's range each way (semitones)
    pub bend_range: f32,
    /// play a held key as a player does, in beats, instead of holding it still
    pub rhythm: bool,
    /// the rhythm's tempo (quarter notes a minute)
    pub tempo: f32,
}

impl Settings {
    /// A drone held still, as the keys and controllers alone play it.
    pub fn still() -> Self {
        Settings { rhythm: false, ..Settings::default() }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings { breath: PRESSURE as f32, mouth: 0.5, toot: false, glide: 0.05, bend_range: 2.0, rhythm: true, tempo: TEMPO }
    }
}

pub struct Core {
    player: Player,
    settings: Settings,
    /// the bore's lowest and highest drones (Hz)
    range: (f64, f64),
    /// keys held, oldest first; the newest sounds. Never holds more than the 128 MIDI notes, so it
    /// never reallocates.
    held: Vec<u8>,
    pedal: bool,
    /// the breath is on: a key is held, or the pedal holds the last drone
    blowing: bool,
    /// the breath the phrase's first note started (0 to 1)
    velocity: f64,
    breath_cc: f64,
    expression: f64,
    pressure: f64,
    /// the pitch wheel, −1 to 1
    bend: f64,
    /// the lips as the mod wheel last put them, which hold until the Toot parameter moves (CC 74
    /// and the Mouth parameter take turns the same way, each setting the tongue when it moves)
    toot_wheel: Option<bool>,
    /// the controller numbers heard since the last [`Core::apply`], a bit each
    heard: u128,
    /// the block's controllers are a host's flood of parameters ([`FLOOD`])
    flooded: bool,
    /// samples in a row below [`SILENT`] since the breath stopped
    quiet: usize,
    quiet_limit: usize,
    asleep: bool,
    rhythm: Rhythm,
    /// how hard the keys and controllers blow, which the rhythm plays at
    gate: f64,
    /// the output's samples to a step of the rhythm, and how many are left before the next
    step: usize,
    until_step: usize,
    fs: f64,
}

impl Core {
    /// Build the player and let it settle, asleep until the first note. Allocates and takes a
    /// moment: call it off the audio thread.
    pub fn new(fs: f64, settings: &Settings) -> Self {
        let player = Player::new(fs, BodyMix::MALE);
        let range = player.range();
        let mut core = Core {
            player,
            settings: *settings,
            range,
            held: Vec::with_capacity(128),
            pedal: false,
            blowing: false,
            velocity: VELOCITY_BREATH.1,
            breath_cc: 1.0,
            expression: 1.0,
            pressure: 0.0,
            bend: 0.0,
            toot_wheel: None,
            heard: 0,
            flooded: false,
            quiet: 0,
            quiet_limit: (QUIET * fs) as usize,
            asleep: false,
            rhythm: Rhythm::new(&BARS, settings.tempo as f64),
            gate: 0.0,
            step: ((RHYTHM_STEP * fs) as usize).max(1),
            until_step: 0,
            fs,
        };
        core.player.set_pressure(settings.breath as f64);
        core.player.set_mouth(settings.mouth as f64);
        core.tighten();
        let mut settling = vec![0.0f32; (fs / 100.0) as usize];
        for _ in 0..(SETTLE * 100.0) as usize {
            core.player.render(&mut settling);
            if settling.iter().all(|x| x.abs() < SETTLED) {
                break;
            }
        }
        core.asleep = true;
        core
    }

    /// The parameters' values for the next samples: call it once at the start of each of the
    /// host's blocks. Only what changed reaches the player.
    pub fn apply(&mut self, s: &Settings) {
        self.heard = 0;
        self.flooded = false;
        let old = self.settings;
        self.settings = *s;
        if s.breath != old.breath {
            self.player.set_pressure(s.breath as f64);
            self.breathe();
        }
        if s.mouth != old.mouth {
            self.player.set_mouth(s.mouth as f64);
        }
        if s.toot != old.toot {
            self.toot_wheel = None;
            self.tighten();
        }
        if s.bend_range != old.bend_range {
            self.bend_bore();
        }
        self.rhythm.bpm = s.tempo as f64;
        if s.rhythm != old.rhythm {
            if s.rhythm {
                self.begin_rhythm();
            } else {
                self.rest();
            }
            self.breathe();
        }
    }

    /// The rhythm from its first beat, on the next sample.
    fn begin_rhythm(&mut self) {
        self.rhythm.restart();
        self.until_step = 0;
    }

    /// The tongue and the lips back where the parameters and controllers have them, out of the
    /// rhythm's hands.
    fn rest(&mut self) {
        self.player.set_stop(Stop::Tip, 0.0);
        self.player.set_mouth(self.settings.mouth as f64);
        self.tighten();
    }

    pub fn event(&mut self, e: Event) {
        match e {
            Event::NoteOn { note, velocity } if note < 128 => {
                let phrase = !self.blowing;
                self.held.retain(|&n| n != note);
                self.held.push(note);
                if phrase {
                    self.velocity = lerp(VELOCITY_BREATH.0, VELOCITY_BREATH.1, clamp(velocity as f64, 0.0, 1.0));
                    self.begin_rhythm();
                }
                self.cut(note, if phrase { JUMP } else { self.settings.glide as f64 });
                self.blowing = true;
                self.asleep = false;
                self.quiet = 0;
                self.breathe();
            }
            Event::NoteOff { note } => {
                let sounding = self.held.last() == Some(&note);
                self.held.retain(|&n| n != note);
                match self.held.last() {
                    Some(&top) if sounding => self.cut(top, self.settings.glide as f64),
                    Some(_) => {}
                    None if !self.pedal => self.stop(),
                    None => {}
                }
            }
            Event::AllOff => {
                self.held.clear();
                self.stop();
            }
            Event::Bend(_) | Event::Pressure(_) if self.flooded => {}
            Event::Bend(v) => {
                self.bend = clamp(2.0 * v as f64 - 1.0, -1.0, 1.0);
                self.bend_bore();
            }
            Event::Pressure(v) => {
                self.pressure = clamp(v as f64, 0.0, 1.0);
                self.breathe();
            }
            Event::Control { cc, value } => self.control(cc, value),
            Event::NoteOn { .. } => {}
        }
    }

    fn control(&mut self, cc: u8, value: f32) {
        if self.flooded {
            return;
        }
        self.heard |= 1 << (cc & 127);
        if self.heard.count_ones() >= FLOOD {
            self.flooded = true;
            self.reset_controllers();
            return;
        }
        let v = clamp(value as f64, 0.0, 1.0);
        match cc {
            1 => {
                let tooting = self.tooting();
                self.toot_wheel = Some(if tooting { value > TOOT_OFF } else { value >= TOOT_ON });
                self.tighten();
            }
            2 => {
                self.breath_cc = v;
                self.breathe();
            }
            11 => {
                self.expression = v;
                self.breathe();
            }
            64 => {
                self.pedal = value >= 0.5;
                if !self.pedal && self.held.is_empty() {
                    self.stop();
                }
            }
            74 => self.player.set_mouth(v),
            120 | 123 => self.event(Event::AllOff),
            121 => self.reset_controllers(),
            _ => {}
        }
    }

    /// Every controller back to rest, as MIDI's "reset all controllers" asks.
    fn reset_controllers(&mut self) {
        self.breath_cc = 1.0;
        self.expression = 1.0;
        self.pressure = 0.0;
        self.bend = 0.0;
        self.bend_bore();
        self.player.set_mouth(self.settings.mouth as f64);
        self.toot_wheel = None;
        self.tighten();
        self.pedal = false;
        if self.held.is_empty() {
            self.stop();
        }
        self.breathe();
    }

    /// Nothing sounding and the controllers at rest, as a host's reset asks. The bore rings down
    /// on its own.
    pub fn reset(&mut self) {
        self.held.clear();
        self.reset_controllers();
    }

    /// The drone for a MIDI note (Hz), moved by octaves into the bore's range.
    fn drone(&self, note: u8) -> f64 {
        let margin = pow(2.0, FOLD_MARGIN / 1200.0);
        let (lo, hi) = (self.range.0 / margin, self.range.1 * margin);
        let mut hz = 440.0 * pow(2.0, (note as f64 - 69.0) / 12.0);
        while hz > hi {
            hz *= 0.5;
        }
        while hz < lo {
            hz *= 2.0;
        }
        hz
    }

    /// Cut the bore for a note, getting there with this time constant (s).
    fn cut(&mut self, note: u8, glide: f64) {
        self.player.set_glide(glide);
        let hz = self.drone(note);
        self.player.set_drone(hz);
    }

    fn bend_bore(&mut self) {
        self.player.set_bend(pow(2.0, self.bend * self.settings.bend_range as f64 / 12.0));
    }

    fn tooting(&self) -> bool {
        self.toot_wheel.unwrap_or(self.settings.toot)
    }

    fn tighten(&mut self) {
        self.player.set_toot(if self.tooting() { 1.0 } else { 0.0 });
    }

    fn stop(&mut self) {
        self.blowing = false;
        self.quiet = 0;
        if self.settings.rhythm {
            self.rest();
        }
        self.breathe();
    }

    fn breathe(&mut self) {
        let gate = if self.blowing {
            let g = self.velocity * self.breath_cc * self.expression * (1.0 + PRESSURE_DEPTH * self.pressure);
            js_min(g, BREATH_MAX / self.settings.breath as f64)
        } else {
            0.0
        };
        self.gate = gate;
        // a rhythm in play takes it from here, at its next step
        if !(self.blowing && self.settings.rhythm) {
            self.player.set_breath(gate);
        }
    }

    /// Whether it is asleep: the breath stopped and the bore fell silent.
    pub fn asleep(&self) -> bool {
        self.asleep
    }

    /// Render the next samples.
    pub fn render(&mut self, out: &mut [f32]) {
        if self.asleep {
            out.fill(0.0);
            return;
        }
        if self.blowing && self.settings.rhythm {
            let mut at = 0;
            while at < out.len() {
                if self.until_step == 0 {
                    self.rhythm.play(&mut self.player, self.gate, self.step as f64 / self.fs);
                    if self.tooting() {
                        self.player.set_toot(1.0);
                    }
                    self.until_step = self.step;
                }
                let n = self.until_step.min(out.len() - at);
                self.player.render(&mut out[at..at + n]);
                at += n;
                self.until_step -= n;
            }
            return;
        }
        if self.blowing {
            self.player.render(out);
            return;
        }
        // the breath has stopped: follow the bore ringing down, a sample at a time so that when it
        // falls asleep doesn't depend on the blocks
        for i in 0..out.len() {
            self.player.render(&mut out[i..i + 1]);
            self.quiet = if out[i].abs() < SILENT { self.quiet + 1 } else { 0 };
            if self.quiet >= self.quiet_limit {
                self.asleep = true;
                out[i + 1..].fill(0.0);
                return;
            }
        }
    }
}
