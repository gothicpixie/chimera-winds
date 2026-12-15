//! A drone played the way a player plays one, to listen to: the rhythm in `rhythm::BARS`. Writes
//! raw 32-bit floats, mono, 48 kHz.
//!
//! `cargo run --release -p chimera-winds --example groove -- out.f32 [seconds] [bpm] [drone, Hz] [throat, cm²]`
use chimera::anatomy::human::BodyMix;
use chimera_winds::didgeridoo::{DEFAULT_DRONE, Player};
use chimera_winds::rhythm::{BARS, Rhythm};

const FS: f64 = 48000.0;

fn main() {
    let path = std::env::args().nth(1).expect("a path");
    let arg = |n: usize, d: f64| std::env::args().nth(n).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (secs, bpm, drone) = (arg(2, 18.0), arg(3, 104.0), arg(4, DEFAULT_DRONE));
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_drone(drone);
    if let Some(throat) = std::env::args().nth(5).and_then(|s| s.parse().ok()) {
        p.set_throat(throat);
    }
    let mut rhythm = Rhythm::new(&BARS, bpm);
    let step = 48; // the rhythm moves every millisecond
    let mut out = vec![0.0f32; (secs * FS) as usize];
    for (i, block) in out.chunks_mut(step).enumerate() {
        let t = (i * step) as f64 / FS;
        if t < secs - 1.0 {
            rhythm.play(&mut p, 1.0, step as f64 / FS);
        } else {
            p.set_breath(0.0);
        }
        p.render(block);
    }
    let mut b = Vec::new();
    for v in &out {
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
}
