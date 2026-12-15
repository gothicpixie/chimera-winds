//! Estimate hand closure once per key. Vent motion remains in the airway solver.
#[cfg(feature = "harmonica-v1")]
use crate::production::cup as predict;
#[cfg(not(feature = "harmonica-v1"))]
include!("arc_weights.rs");
#[cfg(not(feature = "harmonica-v1"))]
fn predict(x: [f64; 3]) -> f64 {
    B1[0]
        + W1.iter()
            .enumerate()
            .map(|(i, w)| {
                w * (B0[i] + x.iter().zip(&W0[i * 3..]).map(|(x, c)| x * c).sum::<f64>()).tanh()
            })
            .sum::<f64>()
}
pub(super) fn closure(midi: f64, velocity: f64, drift: f64) -> f64 {
    let v = 127. * (velocity - 0.25) / 0.75;
    let x = [
        ((midi - 84.) / 10.).clamp(-1.3, 1.1),
        ((v - 110.) / 30.).clamp(-0.9, 0.5),
        drift.clamp(-0.66, 1.),
    ];
    let high = ((midi - 75.) / 6.).clamp(0., 1.);
    high * (90. + 35. * predict(x)).clamp(45., 125.) / 127.
}
#[test]
fn hand_fixture() {
    #[cfg(not(feature = "harmonica-v1"))]
    assert!((predict([0.2, 0., 0.]) - CHECK[0]).abs() < 1e-5);
    for m in 60..=98 {
        for v in [0.25, 0.8, 1.] {
            assert!((0.0..1.0).contains(&closure(m as f64, v, 0.)));
        }
    }
}
