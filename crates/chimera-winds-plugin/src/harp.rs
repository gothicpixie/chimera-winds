//! Single-airway ten-hole C harmonica. Keep the original fingering when bending
//! so the wheel cannot jump to a different reed or compound a scored bend.
mod arc;
mod comb;
mod flow;
mod motor;
mod phrase;
use crate::core::Event;
use chimera::anatomy::human::BodyMix;
use chimera_winds::harmonica::{Fingering, Player};
use nih_plug::prelude::*;

#[derive(Params)]
pub struct HarpParams {
    #[cfg(feature = "harmonica-v1")]
    #[id = "d_harp"]
    d_harp: BoolParam,
    #[cfg(feature = "harmonica-v1")]
    #[id = "amp"]
    amp: FloatParam,
    #[id = "run_shape"]
    arc: FloatParam,
    #[id = "phrase_flow"]
    flow: FloatParam,
    #[id = "feel"]
    feel: FloatParam,
    #[id = "motor"]
    motor: BoolParam,
    #[id = "tract"]
    tract: FloatParam,
    #[id = "independence"]
    independence: FloatParam,
    #[id = "phrasing"]
    phrasing: FloatParam,
    #[id = "connected"]
    connected: BoolParam,
    #[id = "response"]
    response: IntParam,
    #[id = "gain"]
    pub gain: FloatParam,
    #[id = "breath"]
    breath: FloatParam,
    #[id = "mouth"]
    mouth: FloatParam,
    #[id = "cup"]
    cup: FloatParam,
    #[id = "spread"]
    spread: FloatParam,
    #[id = "bend_range"]
    bend: FloatParam,
}

impl Default for HarpParams {
    fn default() -> Self {
        let unit = FloatRange::Linear { min: 0., max: 1. };
        let expression = if cfg!(feature = "harmonica-v1") { 1. } else { 0. };
        Self {
            #[cfg(feature = "harmonica-v1")]
            d_harp: BoolParam::new("D Harp", false),
            #[cfg(feature = "harmonica-v1")]
            amp: FloatParam::new("Amp", 0.8, unit),
            arc: FloatParam::new("Run Shape", expression, unit),
            flow: FloatParam::new("Phrase Flow", expression, unit),
            feel: FloatParam::new("Bend Feel", expression, unit),
            motor: BoolParam::new(if cfg!(feature="harmonica-v1") {"Bend Posture"} else {"Neural Player"}, false),
            tract: FloatParam::new("Vocal Tract", expression, unit),
            independence: FloatParam::new("Reed Independence", expression, unit),
            phrasing: FloatParam::new("Phrasing", expression, unit),
            connected: BoolParam::new("Connected", true),
            response: IntParam::new("Reed Response", 0, IntRange::Linear { min: 0, max: 2 })
                .with_value_to_string(std::sync::Arc::new(|v| {
                    ["Original", "Fixed", if cfg!(feature="harmonica-v1") {"Dynamic"} else {"Neural"}][v as usize].to_owned()
                })),
            gain: FloatParam::new(
                "Gain",
                0.,
                FloatRange::Linear {
                    min: -30.,
                    max: 12.,
                },
            )
            .with_smoother(SmoothingStyle::Linear(20.))
            .with_unit(" dB"),
            breath: FloatParam::new("Breath", 10., FloatRange::Linear { min: 0., max: 16. })
                .with_unit(" cmH2O"),
            mouth: FloatParam::new("Mouth", 0.5, unit),
            cup: FloatParam::new("Cup", 0., unit),
            spread: FloatParam::new("Spread", 0., unit),
            bend: FloatParam::new("Bend Range", 2., FloatRange::Linear { min: 0., max: 3. })
                .with_unit(" st"),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Controls {
    #[cfg(feature = "harmonica-v1")]
    pub d_harp: bool,
    #[cfg(feature = "harmonica-v1")]
    pub amp: f32,
    pub arc: f32,
    pub flow: f32,
    pub feel: f32,
    pub motor: bool,
    pub tract: f32,
    pub independence: f32,
    pub phrasing: f32,
    pub connected: bool,
    pub response: i32,
    pub breath: f32,
    pub mouth: f32,
    pub cup: f32,
    pub spread: f32,
    pub bend: f32,
}

impl HarpParams {
    pub fn settings(&self, _: Option<f64>) -> Controls {
        Controls {
            #[cfg(feature = "harmonica-v1")]
            d_harp: self.d_harp.value(),
            #[cfg(feature = "harmonica-v1")]
            amp: self.amp.value(),
            arc: self.arc.value(),
            flow: self.flow.value(),
            feel: self.feel.value(),
            motor: self.motor.value(),
            tract: self.tract.value(),
            independence: self.independence.value(),
            phrasing: self.phrasing.value(),
            connected: self.connected.value(),
            response: self.response.value(),
            breath: self.breath.value(),
            mouth: self.mouth.value(),
            cup: self.cup.value(),
            spread: self.spread.value(),
            bend: self.bend.value(),
        }
    }
}

#[derive(Clone, Copy)]
struct Key {
    midi: u8,
    fingering: Fingering,
    velocity: f64,
}

pub struct Harp {
    #[cfg(feature = "harmonica-v1")]
    amp: crate::production::amp::Amp,
    transpose: f64,
    closure: f64,
    join: flow::Join,
    motor: motor::Motor,
    phrase: phrase::Phrase,
    controller: crate::reed::Controller,
    player: Player,
    params: Controls,
    held: Vec<Key>,
    sounding: Option<Key>,
    bridge: usize,
    bridge_len: usize,
    chord: bool,
    pedal: bool,
    wheel: f64,
    air: f64,
    expression: f64,
    pressure: f64,
    heard: u128,
    // Allow the reed to die away before sleeping. Keep time in samples.
    tail: usize,
    release: usize,
}

impl Harp {
    pub fn new(fs: f64, s: &Controls) -> Self {
        Self::with_tuning(fs, s, false)
    }

    /// Lab replay using the same relative fingerings on a D harp.
    pub fn with_tuning(fs: f64, s: &Controls, d_harp: bool) -> Self {
        let mut player = Player::with_tuning(fs, BodyMix::MALE, d_harp);
        player.set_tract_loading(s.motor);
        player.set_tract_feedback(s.tract.into());
        player.set_independence(s.independence.into());
        player.set_jet_correction(if s.connected { s.phrasing.into() } else { 0. });
        player.set_pressure(s.breath.into());
        player.set_mouth(s.mouth.into());
        player.set_spread(s.spread.into());
        player.set_cup(s.cup.into());
        Self {
            transpose: if d_harp {2.} else {0.},
            #[cfg(feature = "harmonica-v1")]
            amp: crate::production::amp::Amp::new(fs),
            closure: 0.,
            join: flow::Join::default(),
            motor: motor::Motor::default(),
            phrase: phrase::Phrase::new(fs, s.cup.into(), s.mouth.into()),
            controller: crate::reed::Controller::new(fs),
            player,
            params: *s,
            held: Vec::with_capacity(128),
            sounding: None,
            bridge: 0,
            bridge_len: (fs * 0.032).round() as usize,
            chord: false,
            pedal: false,
            wheel: 0.,
            air: 1.,
            expression: 1.,
            pressure: 0.,
            heard: 0,
            tail: 0,
            release: fs as usize,
        }
    }

    pub fn apply(&mut self, s: &Controls) {
        self.heard = 0;
        let old = self.params;
        self.params = *s;
        if s.motor != old.motor {
            self.motor = motor::Motor::default();
            self.player.set_tract_loading(s.motor);
            self.phrase.until = 0;
            if !s.motor {
                self.player.set_blade(0.,0.);
                self.player.set_lips(0.5,0.5);
                self.player.set_mouth(self.phrase.mouth);
                self.bend();
                self.breathe();
            }
        }
        if s.tract != old.tract {
            self.player.set_tract_feedback(s.tract.into());
            self.phrase.until = 0;
        }
        if old.tract > 0. && (s.tract == 0. || !self.expressive()) {
            self.player.set_lips(0.5,0.5);
            self.player.set_blade(0.,0.);
        }
        if s.independence != old.independence {
            self.player.set_independence(s.independence.into());
        }
        if s.mouth != old.mouth {
            self.phrase.mouth = s.mouth.into();
            self.player.set_mouth(s.mouth.into())
        }
        if s.cup != old.cup {
            self.phrase.cup = s.cup.into();
            self.player.set_cup(s.cup.into())
        }
        if s.spread != old.spread {
            self.player.set_spread(s.spread.into());
            if self.chord && !self.held.is_empty() {
                self.select();
            }
        }
        if s.phrasing != old.phrasing || s.connected != old.connected {
            self.player
                .set_jet_correction(if s.connected { s.phrasing.into() } else { 0. });
            self.phrase.until = 0;
            if !self.expressive() {
                let restore = self.phrase.pending > 0;
                self.phrase.pending = 0;
                self.player.set_mouth(self.phrase.mouth);
                self.player.set_cup(self.phrase.cup);
                self.bend();
                self.breathe();
                if restore && !self.held.is_empty() {
                    self.select();
                }
            }
        }
        if s.connected != old.connected {
            if !self.held.is_empty() {
                self.select();
            } else if !s.connected && self.bridge > 0 {
                self.stop();
            }
        }
        if s.breath != old.breath {
            self.breathe()
        }
        if s.bend != old.bend {
            self.bend()
        }
    }
    fn bend(&mut self) {
        if self.params.motor { return; }
        if let Some(key) = self.sounding {
            self.player
                .set_bend(key.fingering.bend - self.wheel * f64::from(self.params.bend));
        }
    }
    // A controller message can arrive between gesture ticks. Keep the
    // shaped values until the next tick combines the new targets.
    fn gesture_active(&self) -> bool {
        self.sounding.is_some() && (self.expressive() || self.params.motor)
    }
    fn breathe(&mut self) {
        if !self.gesture_active() {
            self.player.set_pressure(f64::from(self.params.breath) * (1. + 0.4 * self.pressure));
        }
        let velocity = self.sounding.map_or(0., |key| key.velocity);
        self.player
            .set_breath(velocity * self.air * self.expression);
    }
    fn expressive(&self) -> bool {
        self.params.connected && self.params.phrasing > 0.
    }
    fn select(&mut self) {
        self.choose(false);
    }
    fn choose(&mut self, pressed: bool) {
        let previous = self.sounding;
        let elapsed = self.phrase.age as f64 / self.phrase.fs;
        self.join = flow::Join::default();
        let (key, mut span) = if self.params.connected {
            comb::shape(&self.held, previous)
        } else {
            (*self.held.last().unwrap(), None)
        };
        self.closure = if span.is_none() && self.held.len() == 1 {
            arc::closure(f64::from(key.midi)+self.transpose, key.velocity, self.phrase.attack_style())
        } else { 0. };
        let continuing = self.params.connected
            && previous.is_some_and(|old| old.fingering.direction == key.fingering.direction);
        if self.expressive() && (pressed || previous.is_none_or(|k| k.midi != key.midi)) {
            let ambiguous = pressed && span.is_some() && !self.chord && self.held.len() == 2;
            self.phrase.begin(key, previous, continuing, ambiguous);
            if self.phrase.pending > 0 {
                span = None;
            }
        } else {
            self.phrase.pending = 0;
        }
        self.bridge = 0;
        if !continuing {
            self.controller.onset();
            self.motor = motor::Motor::default();
        }
        if self.player.play_overbend(key.midi) {
            span = None;
        } else if let Some(shape) = span {
            // The span is constructed around the lead, including split octaves.
            if self.player.play_chord(key.fingering, shape, 1.).is_err() {
                self.player.play(key.fingering);
            }
        } else if continuing && !self.chord && self.params.spread == 0. {
            if self.expressive() && pressed && self.held.len()==1 {
                if let Some(old)=previous {
                    self.join=flow::Join::new(f64::from(key.midi)-f64::from(old.midi),
                        elapsed, f64::from(key.fingering.hole.abs_diff(old.fingering.hole)),
                        f64::from(self.params.flow));
                    self.join.adapt(elapsed, key.midi < old.midi, key.fingering.hole.abs_diff(old.fingering.hole),
                        f64::from(self.params.arc)*f64::from(self.params.flow),self.phrase.attack_style());
                }
            }
            self.player.slide_timed(key.fingering,self.join.duration);
        } else {
            self.player.play(key.fingering);
        }
        self.chord = span.is_some();
        self.sounding = Some(key);
        self.bend();
        self.breathe();
    }
    fn stop(&mut self) {
        self.phrase.pending = 0;
        self.bridge = 0;
        self.chord = false;
        if self.sounding.take().is_some() {
            self.player.set_breath(0.);
            self.tail = self.release;
        }
    }
    fn controllers_off(&mut self) {
        self.wheel = 0.;
        self.pressure = 0.;
        self.air = 1.;
        self.expression = 1.;
        self.pedal = false;
        self.phrase.mouth = self.params.mouth.into();
        self.phrase.cup = self.params.cup.into();
        self.player.set_mouth(self.params.mouth.into());
        self.player.set_cup(self.params.cup.into());
        if self.held.is_empty() {
            self.stop()
        }
        self.bend();
        self.breathe();
    }
    pub fn reset(&mut self) {
        self.held.clear();
        self.controllers_off();
    }
    pub fn event(&mut self, e: Event) {
        // VST3 can replay an entire bank of default controllers on activation.
        let flooded = self.heard.count_ones() >= 32;
        match e {
            Event::NoteOn { note, velocity } if velocity > 0. => {
                let Some(fingering) = Fingering::from_midi(note).or_else(|| Fingering::overbend(note)) else {
                    return;
                };
                let key = Key {
                    midi: note,
                    fingering,
                    velocity: 0.25 + 0.75 * f64::from(velocity.clamp(0., 1.)),
                };
                self.held.retain(|k| k.midi != note);
                self.held.push(key);
                self.choose(true);
            }
            Event::NoteOff { note } | Event::NoteOn { note, .. } => {
                if !self.held.iter().any(|k| k.midi == note) {
                    return;
                }
                self.phrase.pending = 0;
                let top = self.held.last().is_some_and(|k| k.midi == note);
                self.held.retain(|k| k.midi != note);
                if !self.held.is_empty() {
                    if top || self.chord {
                        self.select();
                    }
                } else if top && !self.pedal {
                    if self.params.connected {
                        self.phrase.until = 0;
                        self.bridge = self.bridge_len;
                    } else {
                        self.stop();
                    }
                }
            }
            Event::AllOff => {
                self.held.clear();
                self.stop();
            }
            _ if flooded => {}
            Event::Pressure(v) => {
                self.pressure = v.clamp(0., 1.).into();
                self.breathe()
            }
            Event::Bend(v) => {
                self.wheel = f64::from(v.clamp(0., 1.)) * 2. - 1.;
                self.bend()
            }
            Event::Control { cc, value } => {
                self.heard |= 1 << (cc & 127);
                if self.heard.count_ones() >= 32 {
                    self.controllers_off();
                    return;
                }
                let v = f64::from(value.clamp(0., 1.));
                match cc {
                    1 => {
                        self.phrase.cup = v;
                        if !self.gesture_active() { self.player.set_cup(v); }
                    }
                    2 => {
                        self.air = v;
                        self.breathe()
                    }
                    11 => {
                        self.expression = v;
                        self.breathe()
                    }
                    64 => {
                        self.pedal = v >= 0.5;
                        if self.pedal {
                            self.bridge = 0;
                        }
                        if !self.pedal && self.held.is_empty() {
                            self.stop()
                        }
                    }
                    74 => {
                        self.phrase.mouth = v;
                        if !self.gesture_active() { self.player.set_mouth(v); }
                    }
                    120 | 123 => self.event(Event::AllOff),
                    121 => self.controllers_off(),
                    _ => {}
                }
            }
        }
    }
    pub fn slide_position(&mut self) -> Option<f64> {
        self.player.slide_position()
    }
    pub fn snapshot(&mut self) -> ([f64; 18], [[f64; 10]; 2]) {
        self.player.snapshot()
    }
    pub fn render(&mut self, mut out: &mut [f32]) {
        while !out.is_empty() {
            let Some(key) = self.sounding else {
                self.render_voice(out);
                return;
            };
            let mut n = out.len();
            let active = self.expressive() || self.params.motor;
            if active {
                if self.phrase.until == 0 {
                    let mut g = self.phrase.motion(
                        self.params.phrasing.into(),
                        self.bridge,
                        self.bridge_len, key.midi,
                    );
                    if self.params.tract > 0. {
                        let bend = key.fingering.bend - self.wheel * f64::from(self.params.bend);
                        self.phrase.shape(&mut self.player, &mut g, key, bend, self.chord,
                            f64::from(self.params.tract));
                    }
                    let pressure = f64::from(self.params.breath) * (1. + 0.4 * self.pressure);
                    // A wider lip opening draws on one reservoir. Ease the
                    // push as the chord opens and let the reeds settle.
                    let ease = if self.chord {
                        0.19 - 0.14 * f64::from(self.params.independence)
                    } else if key.midi >= 72 {
                        0.095
                    } else {
                        0.
                    };
                    // Manual wheel and split grips take precedence over scoops.
                    let dip = if self.wheel.abs() < 0.001 && !self.chord {
                        g.dip
                    } else {
                        0.
                    };
                    let intent = key.fingering.bend - self.wheel * f64::from(self.params.bend) + dip;
                    if self.params.motor {
                        self.motor.steer(&mut self.player, key, intent, &mut g, self.chord,
                            f64::from(self.params.feel), self.phrase.until as f64 / self.phrase.fs,
                            self.phrase.attack_style());
                    } else {
                        self.player.set_bend(intent);
                    }
                    if self.expressive() && self.params.flow>0. {
                        g.push*=self.join.push(self.phrase.age as f64 / self.phrase.fs);
                    }
                    if self.expressive() && self.params.arc > 0. && !self.chord {
                        let auto = f64::from(self.params.arc) * self.closure;
                        g.cup += auto * (1. - g.cup);
                    }
                    self.player.set_pressure(
                        pressure * g.push * (1. - ease * f64::from(self.params.phrasing)),
                    );
                    self.player.set_mouth(g.tongue);
                    self.player.set_cup(g.cup);
                }
                n = n.min(self.phrase.until);
                if self.phrase.pending > 0 {
                    n = n.min(self.phrase.pending);
                }
            }
            if self.bridge > 0 {
                n = n.min(self.bridge);
            }
            self.render_voice(&mut out[..n]);
            out = &mut out[n..];
            if active {
                self.phrase.advance(n);
                if self.phrase.pending > 0 {
                    self.phrase.pending -= n;
                    if self.phrase.pending == 0 && self.held.len() > 1 {
                        self.select();
                    }
                }
            }
            if self.bridge > 0 {
                self.bridge -= n;
                if self.bridge == 0 {
                    self.stop();
                }
            }
        }
    }
    fn render_voice(&mut self, out: &mut [f32]) {
        if let Some(key) = self.sounding {
            let air = key.velocity
                * self.air
                * self.expression
                * (1. + 0.4 * self.pressure)
                * f64::from(self.params.breath)
                / 10.;
            self.controller.render(
                &mut self.player,
                self.params.response,
                key.midi as f64,
                air,
                out,
            );
            #[cfg(feature = "harmonica-v1")]
            {
                self.amp.treble = ((key.midi as f64 + self.transpose - 84.) / 7.).clamp(0., 1.);
                self.amp.process(out, self.params.amp);
            }
            return;
        }
        let n = self.tail.min(out.len());
        self.player.render(&mut out[..n]);
        #[cfg(feature = "harmonica-v1")]
        self.amp.process(&mut out[..n], self.params.amp);
        self.tail -= n;
        out[n..].fill(0.);
    }
}

#[cfg(test)]
mod connection_tests {
    use super::*;
    #[test]
    fn gap_has_a_sample_boundary_and_all_off_cancels_it() {
        let s = HarpParams::default().settings(None);
        let mut h = Harp::new(48000., &s);
        let mut buf = [0.; 1536];
        h.event(Event::NoteOn {
            note: 60,
            velocity: 0.8,
        });
        h.render(&mut buf);
        h.event(Event::NoteOff { note: 60 });
        h.render(&mut buf[..1535]);
        assert!(h.sounding.is_some());
        h.render(&mut buf[..1]);
        assert!(h.sounding.is_none());
        h.event(Event::NoteOn {
            note: 60,
            velocity: 0.8,
        });
        h.event(Event::NoteOff { note: 60 });
        h.event(Event::AllOff);
        assert!(h.sounding.is_none());
        assert_eq!(h.bridge, 0);
    }
}

#[cfg(test)]
mod phrasing_tests {
    use super::*;
    fn play(h: &mut Harp, note: u8) {
        h.event(Event::NoteOn {
            note,
            velocity: 0.9,
        });
    }
    fn new() -> Harp {
        let mut s = HarpParams::default().settings(None);
        s.phrasing = 1.;
        Harp::new(48000., &s)
    }
    #[test]
    fn repeated_controls_do_not_pulse_a_held_reed() {
        fn take(repeat: bool) -> Vec<f32> {
            let mut s = HarpParams::default().settings(None);
            s.phrasing = 1.;
            s.connected = true;
            s.tract = 1.;
            let mut h = Harp::with_tuning(48000., &s, true);
            play(&mut h, 91);
            let mut y = vec![0.; 14400];
            h.render(&mut [0.; 137]);
            for (i, block) in y.chunks_mut(480).enumerate() {
                if i == 0 || repeat {
                    for (cc, value) in [(1, 0.6), (2, 0.9), (74, 0.4)] {
                        h.event(Event::Control { cc, value });
                    }
                }
                h.render(block);
            }
            assert!(y.iter().any(|x| x.abs() > 0.0001));
            y
        }
        let a = take(false);
        let b = take(true);
        let peak = a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
        assert!(peak < 1e-6, "repeated controller peak error {peak}");
    }
    #[test]
    fn a_brief_overlap_slides_and_a_held_overlap_opens_the_second_reed() {
        let mut h = new();
        play(&mut h, 60);
        h.render(&mut [0.; 9600]);
        play(&mut h, 64);
        assert!(!h.chord);
        h.render(&mut [0.; 1200]);
        h.event(Event::NoteOff { note: 60 });
        h.render(&mut [0.; 4800]);
        assert!(!h.chord && h.phrase.pending == 0);
        play(&mut h, 67);
        assert!(!h.chord);
        let n = h.phrase.pending;
        assert!((1728..=3120).contains(&n));
        h.render(&mut vec![0.; n - 1]);
        assert!(!h.chord);
        h.render(&mut [0.; 1]);
        assert!(h.chord);
    }
    #[test]
    fn simultaneous_grip_speaks_immediately_and_reversal_starts_fresh() {
        let mut h = new();
        play(&mut h, 60);
        play(&mut h, 64);
        play(&mut h, 67);
        assert!(h.chord && h.phrase.pending == 0);
        h.render(&mut [0.; 1200]);
        play(&mut h, 71);
        // Held G4 moves from 3 blow to 2 draw beside B4.
        assert!(h.chord && !h.phrase.transition);
        assert_eq!(
            h.sounding.unwrap().fingering.direction,
            chimera_winds::harmonica::Direction::Draw
        );
        h.event(Event::NoteOff { note: 67 });
        assert!(!h.chord);
        assert_eq!(h.phrase.pending, 0);
        h.reset();
        assert!(h.sounding.is_none());
    }
}

#[cfg(test)]
mod over_tests {
    use super::*;

    #[test]
    fn opening_reeds_use_opposite_breath_and_restore_held_note() {
        for (note, hole, plate) in [(63,1,1), (75,4,1), (78,5,1), (82,6,1), (85,7,0), (92,9,0)] {
            let mut s = HarpParams::default().settings(None);
            s.independence = 1.;
            let mut h = Harp::new(48000., &s);
            let mut audio = [0.; 14400];
            for n in [72, note] {
                h.event(Event::NoteOn {note: n, velocity: 0.9});
                h.render(&mut audio);
            }
            let (v, r) = h.snapshot();
            assert!(!h.chord && r[plate][hole-1] > 0.3 && r[1-plate][hole-1] < 0.02);
            assert_eq!(v[15] > 0., plate == 1);
            assert!(audio.iter().all(|x| x.is_finite() && x.abs() < 1.));
            h.event(Event::NoteOff { note });
            h.render(&mut audio);
            assert!(h.snapshot().1[0][3] > 0.3);
        }
    }
}

/// Allocate both reed sets at activation. Change key after release, so
/// automation cannot strand a held note on the previous instrument.
#[cfg(feature = "harmonica-v1")]
pub struct Tuned {
    harps: [Harp; 2],
    current: usize,
}
#[cfg(feature = "harmonica-v1")]
impl Tuned {
    pub fn new(fs: f64, s: &Controls) -> Self {
        Self { harps: [false,true].map(|d| Harp::with_tuning(fs,s,d)), current: s.d_harp as usize }
    }
    pub fn apply(&mut self, s: &Controls) {
        for h in &mut self.harps { h.apply(s); }
    }
    pub fn reset(&mut self) {
        for h in &mut self.harps { h.reset(); }
    }
    pub fn event(&mut self, e: Event) {
        match e {
            Event::NoteOn { .. } | Event::NoteOff { .. } => {
                let active = &self.harps[self.current];
                if active.sounding.is_none() && active.tail == 0 && active.held.is_empty() {
                    self.current = active.params.d_harp as usize;
                }
                self.harps[self.current].event(e);
            }
            _ => for h in &mut self.harps { h.event(e); },
        }
    }
    pub fn render(&mut self, out: &mut [f32]) {
        self.harps[self.current].render(out);
    }
}
