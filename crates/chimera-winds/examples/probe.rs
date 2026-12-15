//! Play one held drone and report what came out: level, sounding pitch, and the lips: their
//! peak opening, the pressure across them and the flow through them.
//!
//! `cargo run --release -p chimera-winds --example probe -- [drone Hz] [seconds] [breath] [toot] [mouth] [out.wav]`
use chimera::analysis::pitch::{YinOpts, yin_pitch};
use chimera::anatomy::human::BodyMix;
use chimera_winds::didgeridoo::Player;

const FS: f64 = 48000.0;

fn arg(i: usize, default: f64) -> f64 {
    std::env::args().nth(i).and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn main() {
    let (drone, secs, breath, toot, mouth) = (arg(1, 73.42), arg(2, 2.0), arg(3, 1.0), arg(4, 0.0), arg(5, 0.5));
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_drone(drone);
    p.set_toot(toot);
    p.set_mouth(mouth);
    p.set_breath(breath);
    let n = (secs * FS) as usize;
    let mut out = vec![0.0f32; n];
    let mut lip_max: f64 = 0.0;
    for block in out.chunks_mut(16) {
        p.render(block);
        lip_max = lip_max.max(p.lip_opening());
    }
    let tail = &out[n.saturating_sub(FS as usize / 2)..];
    let rms = (tail.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / tail.len() as f64).sqrt();
    let peak = tail.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
    let frame: Vec<f64> = tail[..4096.min(tail.len())].iter().map(|&x| x as f64).collect();
    let pitch = yin_pitch(&frame, FS, YinOpts { min_f0: Some(30.0), max_f0: Some(600.0), threshold: Some(0.2) });
    let cents = 1200.0 * (pitch.f0 / drone).log2();
    println!(
        "drone {drone:.2} Hz  length {:.1} cm  rms {rms:.4}  peak {peak:.3}  pitch {:.2} Hz ({cents:+.0} ct, aperiodicity {:.2})  lips max {lip_max:.3} cm², {:.2} kPa, {:.2} L/s",
        p.length(),
        pitch.f0,
        pitch.aperiodicity,
        p.lip_pressure(),
        p.lip_flow()
    );
    if let Some(path) = std::env::args().nth(6) {
        write_wav(&path, &out, FS as u32);
        println!("wrote {path}");
    }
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
