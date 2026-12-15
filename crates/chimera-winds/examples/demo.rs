//! A short performance to listen to, written as a 32-bit float WAV.
//!
//! `cargo run --release -p chimera-winds --example demo -- demo.wav`
//!
//! - 0–5 s: a D2 drone; the tongue moves from "oo" to "ee" and back, twice
//! - 5–10 s: breath accents, the pulse a player breathes into a drone
//! - 10–14 s: toots over the drone
//! - 14–19 s: the bore slides from D2 down to A1, then up to D3
//! - 19–24 s: singing into it, a fifth above the drone
//! - 24–26 s: the breath lets go
use chimera::anatomy::human::BodyMix;
use chimera::math::{PI, cos, sin};
use chimera_winds::didgeridoo::Player;

const FS: f64 = 48000.0;
const D2: f64 = 73.42;

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| "demo.wav".into());
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_glide(0.0);
    p.set_drone(D2);
    let step = 240; // controls every 5 ms
    let mut out = vec![0.0f32; (26.0 * FS) as usize];
    for (i, block) in out.chunks_mut(step).enumerate() {
        let t = (i * step) as f64 / FS;
        let breath = if t < 5.0 {
            1.0
        } else if t < 10.0 {
            // accents on every beat at 120 bpm, the breath swelling into each
            let beat = ((t - 5.0) * 2.0).fract();
            0.75 + 0.35 * (-beat * 6.0).exp()
        } else if t < 24.0 {
            1.0
        } else {
            0.0
        };
        p.set_breath(breath);
        p.set_mouth(if t < 5.0 { 0.5 - 0.5 * cos(2.0 * PI * t / 2.5) } else { 0.4 });
        p.set_toot(if (10.5..11.0).contains(&t) || (11.75..12.25).contains(&t) || (13.0..13.6).contains(&t) { 1.0 } else { 0.0 });
        if (14.0..19.0).contains(&t) {
            // a slide down a fifth and up an octave over five seconds
            p.set_glide(0.05);
            let semis = if t < 16.0 { -5.0 * sin(PI / 2.0 * (t - 14.0) / 2.0) } else { -5.0 + 17.0 * sin(PI / 2.0 * (t - 16.0) / 3.0) };
            p.set_drone(D2 * 2f64.powf(semis / 12.0));
        } else if t >= 19.0 {
            p.set_drone(D2);
        }
        p.set_voice(if (19.0..24.0).contains(&t) { Some(D2 * 3.0) } else { None });
        p.render(block);
    }
    let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    write_wav(&path, &out, FS as u32);
    println!("wrote {path}: 26 s, peak {peak:.3}");
}

/// 32-bit float mono WAV.
fn write_wav(path: &str, x: &[f32], rate: u32) {
    let mut b = Vec::with_capacity(44 + 4 * x.len());
    let data = (4 * x.len()) as u32;
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for s in x {
        b.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, b).expect("write wav");
}
