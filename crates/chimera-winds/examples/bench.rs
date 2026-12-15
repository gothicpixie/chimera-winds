//! How much of one core a held drone takes, at common device rates, rendered in 512-sample blocks.
//!
//! `cargo run --release -p chimera-winds --example bench`
use chimera::anatomy::human::BodyMix;
use chimera::voice::human_voice::oversample_for;
use chimera_winds::didgeridoo::Player;
use std::time::Instant;

fn main() {
    for fs in [44100.0, 48000.0, 96000.0] {
        let mut p = Player::new(fs, BodyMix::MALE);
        p.set_breath(1.0);
        p.set_mouth(0.3);
        let mut out = vec![0.0f32; 512];
        for _ in 0..(fs as usize / 512) {
            p.render(&mut out);
        }
        let blocks = (10.0 * fs / 512.0) as usize;
        let t = Instant::now();
        for _ in 0..blocks {
            p.render(&mut out);
        }
        let took = t.elapsed().as_secs_f64();
        // the voice alone, in whole blocks, without the level following the bore sample by sample
        let t = Instant::now();
        for _ in 0..blocks {
            p.voice.render(&mut out);
        }
        let voice = t.elapsed().as_secs_f64();
        let real = blocks as f64 * 512.0 / fs;
        println!("{fs:.0} Hz (simulated at ×{}): {:.1} % of one core ({:.1} % rendering the voice in whole blocks)", oversample_for(fs), 100.0 * took / real, 100.0 * voice / real);
    }
}
