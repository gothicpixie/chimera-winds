//! 100 Hz recurrent controller. No oscillator, sample library or output DSP.
//! See research/harp for the training recordings, limits and held-out test.
mod controls;
use controls::*;

pub struct Controller {
    state: [f64; 10],
    age: f64,
    remaining: usize,
    hop: usize,
}

impl Controller {
    pub fn new(fs: f64) -> Self {
        Self {
            state: [0.; 10],
            age: 1.,
            remaining: 0,
            hop: (fs * 0.01).round().max(1.) as usize,
        }
    }
    pub fn onset(&mut self) {
        self.age = 1.;
        self.remaining = 0;
        self.state.fill(0.);
    }
    fn infer(&mut self, note: f64, breath: f64) -> [f64; 4] {
        let x = [
            ((note - 78.) / 18.).clamp(-1., 1.),
            ((breath - 0.695) / 0.155).clamp(-1., 1.),
            self.age,
        ];
        self.age *= 0.7788007830714049;
        if self.age < 1e-12 {
            self.age = 0.;
        }
        fn dot(w: &[f64], x: &[f64]) -> f64 {
            w.iter().zip(x).map(|(a, b)| a * b).sum()
        }
        self.state = std::array::from_fn(|i| {
            (B[i] + dot(&X[i * 3..], &x) + dot(&R[i * 10..], &self.state)).tanh()
        });
        std::array::from_fn(|i| (C[i] + dot(&W[i * 10..], &self.state)).tanh())
    }
    pub fn render(
        &mut self,
        player: &mut chimera_winds::harmonica::Player,
        mode: i32,
        note: f64,
        air: f64,
        mut out: &mut [f32],
    ) {
        while !out.is_empty() {
            if self.remaining == 0 {
                let attack = self.age;
                let predicted = self.infer(note, air);
                let mut response = match mode {
                    1 => BASE.map(|v| 0.5 * v),
                    2 => predicted,
                    _ => [0.; 4],
                };
                // Keep the starting puff, then ease the extra turbulence.
                // Both experiments keep the unmodified baseline jet.
                response[3] *= 0.17 + 0.63 * attack;
                player.set_reed_response(response);
                self.remaining = self.hop;
            }
            let n = out.len().min(self.remaining);
            player.render(&mut out[..n]);
            self.remaining -= n;
            out = &mut out[n..];
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn matches_mlx_at_low_soft_attack() {
        let mut c = super::Controller::new(48000.);
        for (a, b) in c
            .infer(60., 0.54)
            .iter()
            .zip([0.75154207, 0.196773, -0.23753396, 0.44506933])
        {
            assert!((a - b).abs() < 1e-6);
        }
    }
}
