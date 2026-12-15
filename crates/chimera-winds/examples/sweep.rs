//! Search for an embouchure. Good lips lock to the bore: the drone stays in tune and steady from
//! the shortest bore to the longest and from a soft breath to a hard one. They close for part of
//! each cycle, so the drone buzzes rather than hums, and that lets the tongue colour it.
//!
//! `cargo run --release -p chimera-winds --example sweep -- lips` scores a grid of embouchures:
//! the drone's pitch against the bore's first resonance at three lengths and three lung pressures
//! (8, 14, 20 cmH₂O), its quietest level, how long the lips stay shut, how much of the drone is
//! above its fundamental, and how far moving the tongue from "oo" to "ee" moves its harmonics.
//!
//! `cargo run --release -p chimera-winds --example sweep -- toot` keeps the valve's settings and sweeps
//! the lips' tuning up through the second resonance, at eight lengths and the three pressures.
use chimera::analysis::pitch::{YinOpts, yin_pitch};
use chimera::anatomy::human::BodyMix;
use chimera::math::{PI, cos, sin};
use chimera_winds::didgeridoo::{BORE, EMBOUCHURE, Embouchure, Player};
use std::thread;

/// The lips left to buzz by themselves, which is what these sweeps search: held lips
/// ([`EMBOUCHURE`]'s `swing`) ignore the valve's settings and take their pitch from the player.
const VALVE: Embouchure = Embouchure { swing: 0.0, pull: 69.0, ..EMBOUCHURE };

const FS: f64 = 48000.0;
const PRESSURES: [f64; 3] = [8.0, 14.0, 20.0];

#[derive(Clone, Copy, Debug)]
struct Take {
    lips: Embouchure,
    ratio: f64,
    length: f64,
    pressure: f64,
    mouth: f64,
}

#[derive(Clone, Debug, Default)]
struct Heard {
    /// pitch (Hz), or 0 when silent or aperiodic
    f0: f64,
    rms: f64,
    /// the share of the time the lips are shut
    shut: f64,
    /// levels of the first 24 harmonics (dB)
    harmonics: Vec<f64>,
}

fn play(t: Take) -> Heard {
    let mut p = Player::with(FS, BodyMix::MALE, BORE, t.lips);
    p.set_glide(0.0);
    p.set_pressure(t.pressure);
    p.set_length(t.length);
    p.set_lip_ratio(t.ratio);
    p.set_mouth(t.mouth);
    p.set_breath(1.0);
    let mut settle = vec![0.0f32; FS as usize];
    for block in settle.chunks_mut(128) {
        p.render(block);
    }
    // the last half second, sample by sample, watching the lips
    let n = FS as usize / 2;
    let (mut out, mut shut) = (vec![0.0f64; n], 0usize);
    for x in out.iter_mut() {
        let mut s = [0.0f32];
        p.render(&mut s);
        *x = s[0] as f64;
        shut += (p.lip_opening() <= 0.0) as usize;
    }
    let rms = (out.iter().map(|x| x * x).sum::<f64>() / n as f64).sqrt();
    let pitch = yin_pitch(&out[n - 9600..], FS, YinOpts { min_f0: Some(25.0), max_f0: Some(1000.0), threshold: Some(0.2) });
    let f0 = if rms < 1e-3 || pitch.aperiodicity > 0.3 || !pitch.f0.is_finite() { 0.0 } else { pitch.f0 };
    let harmonics = if f0 > 0.0 { harmonics(&out, f0, 24) } else { vec![] };
    Heard { f0, rms, shut: shut as f64 / n as f64, harmonics }
}

/// Levels (dB) of the first `n` harmonics of `f0`, Hann-windowed over `x`.
fn harmonics(x: &[f64], f0: f64, n: usize) -> Vec<f64> {
    let len = x.len() as f64;
    (1..=n)
        .map(|k| {
            let w = 2.0 * PI * k as f64 * f0 / FS;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let hann = 0.5 - 0.5 * cos(2.0 * PI * i as f64 / len);
                re += v * hann * cos(w * i as f64);
                im -= v * hann * sin(w * i as f64);
            }
            10.0 * (re * re + im * im + 1e-30).log10()
        })
        .collect()
}

/// Every take, on every core.
fn play_all(takes: &[Take]) -> Vec<Heard> {
    let threads = thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    thread::scope(|s| {
        let handles: Vec<_> = takes.chunks(takes.len().div_ceil(threads)).map(|c| s.spawn(move || c.iter().map(|&t| play(t)).collect::<Vec<_>>())).collect();
        handles.into_iter().flat_map(|h| h.join().expect("a sweep thread")).collect()
    })
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

fn lips() {
    let lengths = [BORE.min_length, 0.5 * (BORE.min_length + BORE.max_length), BORE.max_length];
    let resonance = BORE.resonance();
    let mut grid = Vec::new();
    for channel in [0.25, 0.5] {
        for opening in [0.03, 0.04] {
            for rest in [-0.02, -0.03, -0.04] {
                for ratio in [0.65, 0.7, 0.75] {
                    grid.push((Embouchure { channel, opening, rest, damping: 0.05, ..VALVE }, ratio));
                }
            }
        }
    }
    // per embouchure: nine held drones at a neutral tongue, then "oo" and "ee" on the middle bore
    let mut takes = Vec::new();
    for &(lips, ratio) in &grid {
        for length in lengths {
            for pressure in PRESSURES {
                takes.push(Take { lips, ratio, length, pressure, mouth: 0.5 });
            }
        }
        for mouth in [0.0, 1.0] {
            takes.push(Take { lips, ratio, length: lengths[1], pressure: 14.0, mouth });
        }
    }
    let heard = play_all(&takes);
    println!("chan open  rest   damp ratio | cents off f1: mean spread | quietest rms | shut | above h1 dB | tongue dB (rms, max)");
    for (&(lips, ratio), h) in grid.iter().zip(heard.chunks(11)) {
        let held = &h[..9];
        if held.iter().any(|x| x.f0 == 0.0) || h[9].f0 == 0.0 || h[10].f0 == 0.0 {
            let silent = held.iter().filter(|x| x.f0 == 0.0).count();
            println!("{:.2} {:.3} {:+.2} {:.2} {:.2}  | {silent} of 9 drones silent or aperiodic", lips.channel, lips.opening, lips.rest, lips.damping, ratio);
            continue;
        }
        let c: Vec<f64> = held.iter().enumerate().map(|(i, x)| cents(x.f0, resonance.hz(lengths[i / 3]))).collect();
        let mean = c.iter().sum::<f64>() / 9.0;
        let spread = c.iter().cloned().fold(f64::MIN, f64::max) - c.iter().cloned().fold(f64::MAX, f64::min);
        let quietest = held.iter().map(|x| x.rms).fold(f64::MAX, f64::min);
        let shut = held[4].shut;
        let rel = |v: &Vec<f64>| v.iter().map(|d| d - v[0]).collect::<Vec<f64>>();
        let (oo, ee) = (rel(&h[9].harmonics), rel(&h[10].harmonics));
        let above = 10.0 * oo[1..].iter().map(|d| 10f64.powf(d / 10.0)).sum::<f64>().log10();
        // the harmonics 2-20 within 40 dB of the fundamental in either
        let moved: Vec<f64> = (1..20).filter(|&k| oo[k] > -40.0 || ee[k] > -40.0).map(|k| ee[k] - oo[k]).collect();
        let tongue_rms = (moved.iter().map(|d| d * d).sum::<f64>() / moved.len().max(1) as f64).sqrt();
        let tongue_max = moved.iter().map(|d| d.abs()).fold(0.0, f64::max);
        println!(
            "{:.2} {:.3} {:+.2} {:.2} {:.2}  | {mean:+6.1} {spread:5.1}       | {quietest:.3}        | {shut:.2} | {above:6.1}      | {tongue_rms:4.1} {tongue_max:4.1}",
            lips.channel, lips.opening, lips.rest, lips.damping, ratio
        );
    }
}

fn toot() {
    let lengths = [BORE.min_length, 70.0, 80.0, 95.0, 115.0, 140.0, 170.0, BORE.max_length];
    let ratios: Vec<f64> = (0..=10).map(|i| 1.45 + 0.025 * i as f64).collect();
    let mut takes = Vec::new();
    for pressure in PRESSURES {
        for &ratio in &ratios {
            for length in lengths {
                takes.push(Take { lips: VALVE, ratio, length, pressure, mouth: 0.5 });
            }
        }
    }
    let heard = play_all(&takes);
    let resonances: Vec<Vec<f64>> = lengths.iter().map(|&l| BORE.resonances(l, 2)).collect();
    println!("the toot's pitch over the bore's first resonance (· silent or aperiodic), at {lengths:?} cm");
    println!("          f2/f1 {}", resonances.iter().map(|f| format!("{:5.2}", f[1] / f[0])).collect::<Vec<_>>().join(" "));
    for (i, rows) in heard.chunks(lengths.len()).enumerate() {
        let cells: Vec<String> = rows.iter().zip(&resonances).map(|(h, f)| if h.f0 == 0.0 { "    ·".into() } else { format!("{:5.2}", h.f0 / f[0]) }).collect();
        println!("{:2} cmH₂O {:.2}  {}", PRESSURES[i / ratios.len()], ratios[i % ratios.len()], cells.join(" "));
    }
}

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("toot") => toot(),
        _ => lips(),
    }
}
