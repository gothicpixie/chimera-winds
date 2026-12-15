//! Transient relative to the settled bend. Only the two lower draw pairs
//! have observations. The model never drives the sound generator directly.
#[cfg(not(feature = "harmonica-v1"))]
include!("feel_weights.rs");
#[cfg(not(feature = "harmonica-v1"))]
use super::dense;
#[cfg(not(feature = "harmonica-v1"))]
fn run(input: [f64; 4]) -> [f64; 2] {
    let a = dense(&input, &W0, &B0).map(f64::tanh);
    let b = dense(&a, &W1, &B1).map(f64::tanh);
    dense(&b, &W2, &B2)
}
#[derive(Default)]
pub(super) struct Bend {
    active: bool,
    hole: u8,
    age: f64,
    style: f64,
}
impl Bend {
    pub(super) fn adjust(
        &mut self,
        hole: u8,
        target: f64,
        amount: f64,
        dt: f64,
        variant: f64,
    ) -> (f64, f64) {
        if !matches!(hole, 2 | 3) || amount == 0. || self.hole != hole || target < 0.5 {
            self.active = false;
            self.hole = hole;
        }
        if !matches!(hole, 2 | 3) || amount == 0. {
            return (target, 1.);
        }
        if !self.active && target >= 0.85 {
            self.age = 0.;
            self.active = true;
            self.style = variant.clamp(-0.88, 0.88);
        }
        if !self.active || self.age >= 0.60 {
            return (target, 1.);
        }
        // Allow time for the mouth to move before the sound follows it.
        #[cfg(feature = "harmonica-v1")]
        let [pitch, level] = crate::production::attack(hole, self.age, self.style);
        #[cfg(not(feature = "harmonica-v1"))]
        let t = self.age + 0.035;
        #[cfg(not(feature = "harmonica-v1"))]
        let [pitch, level] = run([
            if hole == 2 { -1. } else { 1. },
            2. * (-t / 0.06).exp() - 1.,
            2. * (-t / 0.24).exp() - 1.,
            self.style,
        ]);
        let blend = amount
            // Preserve the full three-semitone stop beyond the training range.
            * ((2.5 - target) * 2.).clamp(0., 1.)
            * ((target - 0.5) / 1.5).clamp(0., 1.)
            * ((0.60 - self.age) / 0.15).clamp(0., 1.);
        self.age += dt;
        (
            (target - blend * pitch.clamp(-0.12, 1.)).max(0.),
            10f64.powf(blend * level.clamp(-0.6, 0.6) * 0.2),
        )
    }
}
#[cfg(not(feature = "harmonica-v1"))]
#[cfg(test)]
#[test]
fn matches_mlx() {
    for (x, y) in run([1., 0.2, -0.1, 0.]).into_iter().zip(CHECK) {
        assert!((x - y).abs() < 1e-5);
    }
}

#[test]
fn scoped_to_low_draw_attacks() {
    let mut b = Bend::default();
    for hole in [0, 1, 4, 5, 6, 7, 8, 9, 10] {
        assert_eq!(b.adjust(hole, 2., 1., 0.002, 0.), (2., 1.));
    }
    for hole in [2, 3] {
        assert_eq!(b.adjust(hole, 2., 0., 0.002, 0.), (2., 1.));
        let (first, _) = b.adjust(hole, 2., 1., 0.002, 0.);
        assert!(first < 1.85 && first > 0.8);
        for _ in 0..310 {
            b.adjust(hole, 2., 1., 0.002, 0.);
        }
        assert_eq!(b.adjust(hole, 2., 1., 0.002, 0.), (2., 1.));
        b.adjust(hole, 0., 1., 0.002, 0.);
        assert_eq!(b.adjust(hole, 2., 1., 0.002, 0.).0, first);
    }
    assert_eq!(b.adjust(3, 3., 1., 0.002, 0.), (3., 1.));
}
