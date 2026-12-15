//! How well the drone sits on the bore: play a drone at lengths across the bore's range, measure
//! its pitch against the bore's first resonance, and print the mean, which is the embouchure's
//! `pull` (what `Player::set_drone` allows for when it cuts the bore).
//!
//! `cargo run --release -p chimera-winds --example tune`
use chimera::analysis::pitch::{YinOpts, yin_pitch};
use chimera::anatomy::human::BodyMix;
use chimera_winds::didgeridoo::{BORE, Player};

const FS: f64 = 48000.0;

/// The pitch the drone sounds at this length (Hz), and the bore's first resonance there.
pub fn sounding(length: f64) -> (f64, f64) {
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_glide(0.0);
    p.set_length(length);
    p.set_breath(1.0);
    let mut out = vec![0.0f32; (1.5 * FS) as usize];
    for block in out.chunks_mut(128) {
        p.render(block);
    }
    let frame: Vec<f64> = out[out.len() - 8192..].iter().map(|&x| x as f64).collect();
    (yin_pitch(&frame, FS, YinOpts { min_f0: Some(25.0), max_f0: Some(600.0), threshold: Some(0.2) }).f0, p.tuning.hz(length))
}

fn main() {
    let lengths: Vec<f64> = (0..8).map(|i| BORE.min_length + (BORE.max_length - BORE.min_length) * i as f64 / 7.0).collect();
    let mut cents = Vec::new();
    for l in lengths {
        let (hz, f1) = sounding(l);
        if hz > 0.0 {
            let c = 1200.0 * (hz / f1).log2();
            cents.push(c);
            println!("length {l:6.1} cm  sounds {hz:7.2} Hz  resonance {f1:7.2} Hz  {c:+5.1} ct");
        } else {
            println!("length {l:6.1} cm  silent  (resonance {f1:7.2} Hz)");
        }
    }
    let mean = cents.iter().sum::<f64>() / cents.len() as f64;
    let spread = cents.iter().map(|c| (c - mean).abs()).fold(0.0, f64::max);
    println!("pull {mean:+.1} ct, every length within {spread:.1} ct of it ({} of 8 sounded)", cents.len());
}
