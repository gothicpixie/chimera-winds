//! A biased, soft-clipping preamp followed by a small speaker.
//! Evaluate the transfer curve at twice the host rate, then decimate
//! with a three-tap triangular filter. No lookahead or extra blocks.
pub struct Amp {
    last: f64,
    clipped: f64,
    dc: f64,
    body: f64,
    speaker: f64,
    rates: [f64; 3],
    scoop: Peak,
    presence: Peak,
    high: f64,
    slew: f64,
    pub treble: f64,
    rng: u32,
    envelope: f64,
    air: [f64; 3],
    air_gain: f64,
    air_rates: [f64; 2],
}
impl Amp {
    pub fn new(fs: f64) -> Self {
        Self {
            scoop: Peak::new(fs, 3350., 3., -14.),
            presence: Peak::new(fs, 5120., 3., 13.),
            high: 0.,
            rng: 0xab76_7b85,
            envelope: 0.,
            air: [0.; 3],
            air_gain: 0.39 * (fs / 48000.).sqrt(),
            air_rates: [900., 2800.].map(|f| 1. - (-std::f64::consts::TAU * f / fs).exp()),
            treble: 0.,
            slew: 1. - (-1. / (fs * 0.008)).exp(),
            last: 0.,
            clipped: 0.,
            dc: 0.,
            body: 0.,
            speaker: 0.,
            rates: [140., 2100., 5500.].map(|f| 1. - (-std::f64::consts::TAU * f / fs).exp()),
        }
    }
    pub fn process(&mut self, out: &mut [f32], mix: f32) {
        let [hp, mid, lp] = self.rates;
        let bias = 0.26_f64.tanh();
        let clip = |x: f64| ((x * 15. + 0.26).tanh() - bias) / 11.;
        for sample in out {
            let x = f64::from(*sample);
            let end = clip(x);
            let y = (self.clipped + 2. * clip(0.5 * (self.last + x)) + end) * 0.25;
            self.clipped = end;
            self.last = x;
            self.dc += hp * (y - self.dc);
            let ac = y - self.dc;
            self.body += mid * (ac - self.body);
            self.speaker += lp * (ac + 1.8 * (ac - self.body) - self.speaker);
            // Crossfade into the treble voicing over a reed attack.
            self.high += self.slew * (self.treble - self.high);
            let bright = self.presence.tick(self.scoop.tick(self.speaker));
            let wet = self.speaker + self.high * (bright - self.speaker);
            // Band-limit turbulent air and let the reed envelope gate it.
            // No noise source runs independently of the physical signal.
            self.rng ^= self.rng << 13;
            self.rng ^= self.rng >> 17;
            self.rng ^= self.rng << 5;
            let noise = f64::from(self.rng as i32) / 2147483648.;
            let [lo, hi] = self.air_rates;
            self.air[0] += lo * (noise - self.air[0]);
            self.air[1] += hi * (noise - self.air[0] - self.air[1]);
            self.air[2] += hi * (self.air[1] - self.air[2]);
            self.envelope += self.slew * (wet.abs() - self.envelope);
            let wet = wet + self.air_gain * self.envelope * self.air[2];
            *sample += mix * (wet as f32 - *sample);
        }
    }
}

// Fixed peaking biquad in transposed direct form II.
struct Peak {
    b0: f64,
    b1: f64,
    b2: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}
impl Peak {
    fn new(fs: f64, hz: f64, q: f64, db: f64) -> Self {
        let w = std::f64::consts::TAU * hz / fs;
        let alpha = w.sin() / (2. * q);
        let gain = 10_f64.powf(db / 40.);
        let a0 = 1. + alpha / gain;
        Self {
            b0: (1. + alpha * gain) / a0,
            b1: -2. * w.cos() / a0,
            b2: (1. - alpha * gain) / a0,
            a2: (1. - alpha / gain) / a0,
            z1: 0.,
            z2: 0.,
        }
    }
    fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * (x - y) + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}
