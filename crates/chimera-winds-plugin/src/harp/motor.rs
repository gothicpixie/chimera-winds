//! 500 Hz inverse posture model. The output is a coordinated movement,
//! never an oscillator frequency or a direct pitch command.
mod feel;
#[cfg(not(feature = "harmonica-v1"))]
mod weights;
use super::{Key, Player, phrase::Motion};
use chimera_winds::harmonica::Direction;
#[cfg(feature = "harmonica-v1")]
use crate::production::posture;
#[cfg(not(feature = "harmonica-v1"))]
use weights::*;

#[cfg(not(feature = "harmonica-v1"))]
fn dense<const N: usize>(x: &[f64], w: &[f64], b: &[f64; N]) -> [f64; N] {
    std::array::from_fn(|i| {
        b[i] + x
            .iter()
            .zip(&w[i * x.len()..])
            .map(|(u, v)| u * v)
            .sum::<f64>()
    })
}
#[cfg(not(feature = "harmonica-v1"))]
fn posture(x: [f64; 4]) -> f64 {
    let a = dense(&x, &W0, &B0).map(f64::tanh);
    let b = dense(&a, &W1, &B1).map(f64::tanh);
    dense(&b, &W2, &B2)[0].clamp(0., 1.)
}

#[derive(Default)]
pub(super) struct Motor {
    attack: feel::Bend,
    last: f64,
    speed: f64,
    pressure: f64,
}
impl Motor {
    pub(super) fn steer(
        &mut self,
        player: &mut Player,
        key: Key,
        intent: f64,
        gesture: &mut Motion,
        chord: bool,
        feel: f64,
        dt: f64,
        variant: f64,
    ) {
        let (p, actual, travel) = player.motor_state();
        let f = key.fingering;
        let limit = f.max_bend();
        let target = intent.clamp(0., limit);
        let hole = if !chord && f.direction == Direction::Draw {
            f.hole
        } else {
            0
        };
        let (target, push) = self.attack.adjust(hole, target, feel, dt, variant);
        gesture.push *= push;
        self.pressure += 0.16 * (p.abs() - self.pressure);
        self.speed += 0.25 * ((target - self.last) - self.speed);
        self.last = target;
        let q = if limit > 0. && target > 0. {
            // Anticipate the measured motor lag on fast changes. A limited
            // correction depends on actual participation of the locked pair.
            let request = (target + 0.24 * (target - actual) + 6. * self.speed).clamp(0., limit);
            posture([
                2. * (request / limit).sqrt() - 1.,
                limit - 2.,
                (self.pressure / 5000. - 1.).clamp(-0.3, 1.),
                if f.direction == Direction::Draw {
                    1.
                } else {
                    -1.
                },
            ])
        } else {
            0.
        };
        let sweep = (travel / 5.).min(1.);
        player.set_blade(0.065 + 0.92 * q, 0.07 + 0.86 * q);
        player.set_lips(
            0.52 - 0.25 * q + if chord { 0.10 } else { 0.06 * sweep },
            0.62 + 0.23 * q,
        );
        gesture.tongue = (gesture.tongue - 0.31 * q).clamp(0., 1.);
        gesture.push *= 1. + 0.35 * sweep + 0.12 * self.speed.clamp(-1., 1.);
    }
}
#[cfg(not(feature = "harmonica-v1"))]
#[cfg(test)]
#[test]
fn mlx_fixture() {
    assert!((posture([0.2, 1., 0.1, 1.]) - CHECK[0]).abs() < 1e-5);
}
