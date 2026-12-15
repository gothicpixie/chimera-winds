//! Scratch: the drone's spectrum against the embouchure. Args: name=value pairs over EMBOUCHURE's
//! fields, plus drone=, breath=, mouth=, loss=. Prints one line.
use chimera::analysis::pitch::{YinOpts, yin_pitch};
use chimera::anatomy::human::BodyMix;
use chimera_winds::didgeridoo::{BORE, EMBOUCHURE, Player};

const FS: f64 = 48000.0;
const THIRDS: [f64; 10] = [400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0, 3150.0];
static mut THIRD: [f64; 10] = [0.0; 10];

fn main() {
    let mut e = EMBOUCHURE;
    let mut b = BORE;
    let (mut drone, mut breath, mut mouth, mut pressure, mut glottis) = (73.42, 1.0, 0.5, 14.0, -10.0);
    let (mut sweep, mut secs, mut lo, mut hi) = (0.0, 2.0, 0.0, 1.0);
    for a in std::env::args().skip(1) {
        let (k, v) = a.split_once('=').expect("name=value");
        let v: f64 = v.parse().expect("a number");
        match k {
            "width" => e.width = v,
            "slit" => e.slit = v,
            "forced" | "swing" => e.swing = v,
            "bias" | "shut" => e.shut = v,
            "hiss" => e.hiss = v,
            "tightswing" => e.tight_swing = v,
            "opening" => e.opening = v,
            "damping" => e.damping = v,
            "rest" => e.rest = v,
            "channel" => e.channel = v,
            "relaxed" => e.relaxed = v,
            "pull" => e.pull = v,
            "loss" => b.loss = v,
            "bell" => b.bell = v,
            "flare" => b.flare = v,
            "boremouth" => b.mouth = v,
            "drone" => drone = v,
            "breath" => breath = v,
            "mouth" => mouth = v,
            "pressure" => pressure = v,
            "glottis" => glottis = v,
            "sweep" => sweep = v,
            "secs" => secs = v,
            "lo" => lo = v,
            "hi" => hi = v,
            _ => panic!("unknown {k}"),
        }
    }
    let mut p = Player::with(FS, BodyMix::MALE, b, e);
    p.set_drone(drone);
    p.set_pressure(pressure);
    p.set_mouth(mouth);
    p.set_breath(breath);
    if glottis > -9.0 {
        p.set_throat(glottis);
    }
    let n = (secs * FS) as usize;
    let mut out = vec![0.0f32; n];
    let (mut shut, mut peak, mut count) = (0usize, 0.0f64, 0usize);
    let mut inside: Vec<u8> = Vec::new();
    let dump = std::env::var("LIPSWEEP_INSIDE").ok();
    for (i, o) in out.chunks_mut(1).enumerate() {
        if sweep > 0.0 && i % 64 == 0 {
            let t = i as f64 / FS;
            p.set_mouth(lo + (hi - lo) * (0.5 - 0.5 * (2.0 * std::f64::consts::PI * sweep * t).cos()));
        }
        p.render(o);
        if i > n / 2 {
            let a = p.lip_opening();
            shut += (a <= 0.0) as usize;
            peak = peak.max(a);
            count += 1;
            if dump.is_some() && i + (FS as usize) / 2 > n {
                let (then, u, pm, pb) = p.lip_state();
                for v in [then, u, pm, pb] {
                    inside.extend_from_slice(&(v as f32).to_le_bytes());
                }
            }
        }
    }
    if let Some(path) = dump {
        std::fs::write(path, &inside).unwrap();
    }
    if let Ok(path) = std::env::var("LIPSWEEP_WAV") {
        let mut b = Vec::new();
        for v in &out {
            b.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(path, b).unwrap();
    }
    let x: Vec<f64> = out[n / 2..].iter().map(|&v| v as f64).collect();
    // The tight threshold first: a looser one takes a lag only the "ee" band repeats at for the
    // period. A moving tongue makes the drone less periodic than that allows (about 0.09), so
    // loosen it until a pitch is found.
    let yin = |threshold: f64| yin_pitch(&x, FS, YinOpts { min_f0: Some(25.0), max_f0: Some(1000.0), threshold: Some(threshold) });
    let y = [0.05, 0.1, 0.2].into_iter().map(yin).find(|y| y.f0 > 0.0).unwrap_or_else(|| yin(0.2));
    let f0 = y.f0;
    let rms = (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt();
    // harmonic powers by projection, Hann-windowed
    let mut bands = [0.0f64; 6];
    let edges = [0.0, 150.0, 400.0, 1000.0, 2000.0, 4000.0, 8000.0];
    let mut total = 0.0;
    let m = x.len();
    let mut h = 1;
    while (h as f64) * f0 < 8000.0 && f0 > 20.0 {
        let w = 2.0 * std::f64::consts::PI * h as f64 * f0 / FS;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, v) in x.iter().enumerate() {
            let win = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / m as f64).cos();
            re += v * win * (w * i as f64).cos();
            im += v * win * (w * i as f64).sin();
        }
        let pw = re * re + im * im;
        total += pw;
        let f = h as f64 * f0;
        for (k, c) in THIRDS.iter().enumerate() {
            if f >= c / 1.1225 && f < c * 1.1225 {
                unsafe { THIRD[k] += pw };
            }
        }
        for k in 0..6 {
            if f >= edges[k] && f < edges[k + 1] {
                bands[k] += pw;
            }
        }
        h += 1;
    }
    let db = |v: f64| 10.0 * (v / total + 1e-15).log10();

    println!(
        "{:6.1} ct  ap {:.2}  shut {:2.0}%  open {:.3} cm2  flow {:.2} L/s  rms {:.3}  | <150 {:5.1}  150-400 {:5.1}  400-1k {:5.1}  1-2k {:5.1}  2-4k {:5.1}  4-8k {:5.1}",
        1200.0 * (f0 / drone).log2(), y.aperiodicity, 100.0 * shut as f64 / count as f64, peak, p.lip_flow(), rms,
        db(bands[0]), db(bands[1]), db(bands[2]), db(bands[3]), db(bands[4]), db(bands[5])
    );
    #[allow(static_mut_refs)]
    let t: Vec<String> = unsafe { THIRD.iter().map(|v| format!("{:4.0}", db(*v))).collect() };
    println!("      thirds 400..3150: {}", t.join(" "));
}
