//! No set_bend, no pitch messages. One unbroken B4 draw.
use chimera::anatomy::human::BodyMix;
use chimera_winds::harmonica::{Fingering, Player};
fn main() {
    let mut p = Player::new(48000., BodyMix::MALE);
    p.set_independence(1.);
    p.set_tract_feedback(1.);
    p.set_tract_loading(true);
    p.play(Fingering::from_midi(71).unwrap());
    p.set_pressure(10.);
    p.set_breath(0.9);
    let mut audio = vec![];
    let mut block = [0f32; 96];
    let knots = [
        (0, 0.),
        (450, 0.),
        (750, 1.),
        (1190, 1.),
        (1430, 0.),
        (1640, 0.),
        (1760, 0.83),
        (1910, 0.18),
        (2020, 1.),
        (2250, 1.),
        (2550, 0.),
        (3200, 0.),
    ];
    for ms in (0..3200).step_by(2) {
        let w = knots
            .windows(2)
            .find(|w| ms >= w[0].0 && ms < w[1].0)
            .unwrap();
        let t = (ms - w[0].0) as f64 / (w[1].0 - w[0].0) as f64;
        let u = w[0].1 + (w[1].1 - w[0].1) * t * t * (3. - 2. * t);
        p.set_blade(0.065 + 0.92 * u, 0.07 + 0.86 * u);
        p.set_lips(0.52 - 0.25 * u, 0.62 + 0.23 * u);
        p.set_mouth(0.5 - 0.31 * u);
        if ms == 2780 {
            p.set_breath(0.);
        }
        p.render(&mut block);
        audio.extend(block);
    }
    std::fs::write(
        "free.raw",
        audio
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect::<Vec<_>>(),
    )
    .unwrap();
}
