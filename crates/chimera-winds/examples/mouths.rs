//! The drone's level at each place of the tongue, for a few drones and breaths: where the mouth
//! takes the drone away.
//!
//! `cargo run --release -p chimera-winds --example mouths`
use chimera::anatomy::human::BodyMix;
use chimera_winds::didgeridoo::Player;

const FS: f64 = 48000.0;

fn main() {
    for drone in [61.74, 73.42, 91.7, 110.0] {
        for breath in [0.65, 0.8, 1.0] {
            let mut line = format!("{drone:6.2} Hz, breath {breath:.2}:");
            for m in 0..=10 {
                let mut p = Player::new(FS, BodyMix::MALE);
                p.set_drone(drone);
                p.set_mouth(m as f64 / 10.0);
                p.set_breath(breath);
                let mut out = vec![0.0f32; (1.5 * FS) as usize];
                p.render(&mut out);
                let tail = &out[FS as usize..];
                let rms = (tail.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / tail.len() as f64).sqrt();
                line += &format!(" {:5.1}", 20.0 * rms.max(1e-9).log10());
            }
            println!("{line}");
        }
    }
}
