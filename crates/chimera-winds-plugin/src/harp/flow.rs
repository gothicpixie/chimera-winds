//! Timing and energy contour for connected single-hole changes.
#[cfg(feature = "harmonica-v1")]
use crate::production::slide as predict;
#[cfg(not(feature = "harmonica-v1"))]
include!("flow_weights.rs");
#[cfg(not(feature = "harmonica-v1"))]
fn predict(x: [f64; 3]) -> [f64; 3] {
    let h: [f64; 8] = std::array::from_fn(|i| {
        (B0[i] + x.iter().zip(&W0[3 * i..]).map(|(x, w)| x * w).sum::<f64>()).tanh()
    });
    std::array::from_fn(|i| B1[i] + h.iter().zip(&W1[8 * i..]).map(|(x, w)| x * w).sum::<f64>())
}
#[derive(Default)]
pub(super) struct Join {
    pub(super) duration: f64,
    pressure: f64,
}
impl Join {
    pub(super) fn new(interval: f64, elapsed: f64, holes: f64, amount: f64) -> Self {
        if amount <= 0. || holes == 0. || elapsed < 0.018 {
            return Self::default();
        }
        let d = (interval / 8.).clamp(-1., 1.);
        let [time, dip, _] = predict([d, d.abs(), ((elapsed - 0.24) / 0.24).clamp(-0.8, 1.5)]);
        // Pitch anchors include parts of both notes. Keep a lower bound on
        // travel time for large moves outside the measured interval range.
        let old = (0.028 + 0.022 * holes).min(0.145);
        let seconds = (0.055 + 0.04 * time).clamp(0.028 + 0.009 * holes, 0.145);
        let duration = old + amount * (seconds - old);
        // Pressure is a bounded correction, not an audio gain. Account for
        // the existing drop across multiple holes. Do not infer new velocity.
        let expected = (0.8 * holes).min(5.);
        let pressure = amount * ((expected - (dip * 6.).clamp(-1., 6.)) * 0.085).clamp(-0.32, 0.32);
        Self { duration, pressure }
    }
    // Favor a distinct landing when the last inter-onset interval was short.
    // Bound the correction by distance and retain the learned timing on long leaps.
    pub(super) fn adapt(&mut self, elapsed: f64, down: bool, holes: u8, amount: f64, drift: f64) {
        if self.duration <= 0. || amount <= 0. {
            return;
        }
        let fast = ((0.31 - elapsed) / 0.18).clamp(0., 1.);
        let floor = 0.014 + 0.006 * f64::from(holes);
        let quick = (self.duration * (0.56 + 0.16 * drift)).max(floor);
        self.duration += amount * fast * (quick - self.duration).min(0.);
        if down {
            let wide = ((f64::from(holes) - 1.) / 4.).clamp(0., 1.);
            self.pressure += amount * wide * (0.21 - self.pressure).max(0.);
        }
    }
    pub(super) fn push(&self, t: f64) -> f64 {
        if t >= self.duration {
            return 1.;
        }
        let q = t / self.duration;
        1. + self.pressure * 4. * q * (1. - q)
    }
}
#[test]
fn timing_and_endpoints() {
    #[cfg(not(feature = "harmonica-v1"))]
    for (a, b) in predict([-0.5, 0.5, 0.]).iter().zip(CHECK) {
        assert!((a - b).abs() < 1e-5);
    }
    for n in -24..=24 {
        let g = Join::new(n as f64, 0.18, 5., 1.);
        assert!((0.073..=0.145).contains(&g.duration));
        assert_eq!(g.push(0.), 1.);
        assert_eq!(g.push(g.duration), 1.);
        assert!((0.67..1.33).contains(&g.push(g.duration / 2.)));
    }
    assert_eq!(Join::new(5., 0.3, 2., 0.).duration, 0.);
}

#[test]
fn fast_landing_and_return_support() {
    let mut g = Join::new(-4., 0.10, 2., 1.);
    let original = g.duration;
    g.adapt(0.10, true, 2, 0., 0.);
    assert_eq!(original, g.duration);
    g.adapt(0.10, true, 2, 1., 0.);
    assert!(g.duration >= 0.026 && g.duration < original);
    let mut wide = Join::new(-16., 0.4, 6., 1.);
    wide.adapt(0.4, true, 6, 1., 0.);
    assert!(wide.push(wide.duration / 2.) >= 1.20);
}
