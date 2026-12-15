use chimera::anatomy::human::BodyMix;
use chimera_winds::harmonica::{Direction, Fingering, Player};
fn main() {
    for n in [62, 67, 71, 74, 81, 88, 91, 96] {
        let f = Fingering::from_midi(n).unwrap();
        if f.max_bend() == 0. {
            continue;
        }
        for breath in [0.48, 0.72, 0.9, 1.] {
            let mut p = Player::new(48000., BodyMix::MALE);
            p.set_independence(1.);
            p.set_tract_feedback(1.);
            p.set_tract_loading(true);
            p.play(f);
            p.set_breath(breath);
            p.set_pressure(10.);
            let mut buf = [0f32; 9600];
            for i in 0..=12 {
                let u = i as f64 / 12.;
                p.set_blade(0.065 + 0.92 * u, 0.07 + 0.86 * u);
                p.set_lips(0.52 - 0.25 * u, 0.62 + 0.23 * u);
                p.set_mouth(0.5 - 0.31 * u);
                p.render(&mut buf);
                let (pr, b, _) = p.motor_state();
                println!(
                    "{} {} {} {} {} {} {} {}",
                    n,
                    f.max_bend(),
                    u8::from(f.direction == Direction::Draw),
                    breath,
                    u,
                    pr.abs(),
                    b,
                    p.flow()
                );
            }
        }
    }
}
