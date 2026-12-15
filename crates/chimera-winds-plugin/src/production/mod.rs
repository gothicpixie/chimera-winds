//! Fixed-point calibration curves. All interpolation happens at event or
//! control rate. There is no file access or allocation during playback.
mod calibration;
use calibration::*;

fn axis(x: f64, last: usize) -> (usize, f64) {
    let v = x.clamp(0., last as f64);
    let i = (v as usize).min(last - 1);
    (i, v - i as f64)
}
fn surface<const N: usize>(data: &[i16], rows: usize, cols: usize, a: f64, b: f64) -> [f64; N] {
    let (i, u) = axis(a, rows - 1);
    let (j, v) = axis(b, cols - 1);
    std::array::from_fn(|k| {
        let row = |r: usize| {
            let m = (r * cols + j) * N + k;
            (1. - v) * f64::from(data[m]) + v * f64::from(data[m + N])
        };
        ((1. - u) * row(i) + u * row(i + 1)) / 4096.
    })
}
pub(crate) fn cup([note, velocity, drift]: [f64; 3]) -> f64 {
    let i = (note * 10. + 13.).round().clamp(0., 24.) as usize;
    surface::<1>(
        &CUP[i * 13 * 11..],
        13,
        11,
        (velocity + 0.9) * 12. / 1.4,
        (drift + 0.66) * 10. / 1.66,
    )[0]
}
pub(crate) fn slide([distance, _, elapsed]: [f64; 3]) -> [f64; 3] {
    let [time, dip] = surface::<2>(
        &SLIDE,
        17,
        33,
        8. + distance * 8.,
        (elapsed + 0.8) * 32. / 2.3,
    );
    [time, dip, 0.]
}
pub(crate) fn posture([bend, range, pressure, plate]: [f64; 4]) -> f64 {
    let i = (range + 1.).round().clamp(0., 2.) as usize + if plate > 0. { 3 } else { 0 };
    surface::<1>(
        &POSTURE[i * 49 * 15..],
        49,
        15,
        (bend + 1.) * 24.,
        (pressure + 0.3) * 14. / 1.3,
    )[0]
}
pub(crate) fn attack(hole: u8, age: f64, style: f64) -> [f64; 2] {
    let offset = if hole == 2 { 0 } else { 121 * 11 * 2 };
    surface(
        &ATTACK[offset..],
        121,
        11,
        age * 200.,
        (style + 0.88) * 10. / 1.76,
    )
}

pub(crate) struct Controller {
    tick: usize,
    remaining: usize,
    hop: usize,
}
impl Controller {
    pub fn new(fs: f64) -> Self {
        Self {
            tick: 0,
            remaining: 0,
            hop: (fs * 0.01).round().max(1.) as usize,
        }
    }
    pub fn onset(&mut self) {
        self.tick = 0;
        self.remaining = 0;
    }
    fn response(&self, mode: i32, note: f64, air: f64) -> [f64; 4] {
        let mut values = match mode {
            1 => FIXED.map(|x| f64::from(x) / 4096.),
            2 => {
                let (i, u) = axis((note - 60.) / 2., 18);
                let at = |row: usize| {
                    surface::<4>(
                        &REED[row * 11 * 41 * 4..],
                        11,
                        41,
                        (air - 0.54) * 10. / 0.31,
                        self.tick as f64,
                    )
                };
                let a = at(i);
                let b = at(i + 1);
                std::array::from_fn(|k| a[k] + u * (b[k] - a[k]))
            }
            _ => return [0.; 4],
        };
        values[3] *= 0.17 + 0.63 * (-0.25 * self.tick as f64).exp();
        values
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
                player.set_reed_response(self.response(mode, note, air));
                self.tick = (self.tick + 1).min(40);
                self.remaining = self.hop;
            }
            let n = self.remaining.min(out.len());
            player.render(&mut out[..n]);
            out = &mut out[n..];
            self.remaining -= n;
        }
    }
}
#[test]
fn curves_stay_in_range() {
    let mut c = Controller::new(48000.);
    for i in 0..=40 {
        c.tick = i;
        for key in 55..=101 {
            for air in [0., 0.54, 0.63, 0.84, 1.6] {
                assert_eq!(c.response(0, key as f64, air), [0.; 4]);
                for v in c.response(2, key as f64, air) {
                    assert!(v.abs() <= 1.);
                }
            }
        }
    }
    for sign in [-1., 1.] {
        for limit in [-1., 0., 1.] {
            for p in [-0.3, 0., 1.] {
                for bend in -50..=50 {
                    assert!((0.0..=1.0).contains(&posture([bend as f64 / 50., limit, p, sign])));
                }
            }
        }
    }
}

pub(crate) mod amp;
