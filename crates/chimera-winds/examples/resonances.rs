//! The bore's resonances as the engine models them: the linearised network of the bore alone,
//! driven by a flow at the mouthpiece, its peaks of radiated flow (the input impedance's maxima).
//! Prints the first three across the bore's lengths and fits the first to `speed / (length + end)`.
//!
//! `cargo run --release -p chimera-winds --example resonances`
use chimera_winds::didgeridoo::BORE;

fn main() {
    let mut fit = Vec::new();
    for i in 0..=10 {
        let length = BORE.min_length + (BORE.max_length - BORE.min_length) * i as f64 / 10.0;
        let f = BORE.resonances(length, 3);
        println!("length {length:6.1} cm  f1 {:7.2} Hz  f2 {:7.2} Hz ({:.2}×)  f3 {:7.2} Hz ({:.2}×)", f[0], f[1], f[1] / f[0], f[2], f[2] / f[0]);
        fit.push((length, f[0]));
    }
    // least squares on 1/f = a·L + b
    let n = fit.len() as f64;
    let (sx, sy) = (fit.iter().map(|p| p.0).sum::<f64>(), fit.iter().map(|p| 1.0 / p.1).sum::<f64>());
    let sxx = fit.iter().map(|p| p.0 * p.0).sum::<f64>();
    let sxy = fit.iter().map(|p| p.0 / p.1).sum::<f64>();
    let a = (n * sxy - sx * sy) / (n * sxx - sx * sx);
    let b = (sy - a * sx) / n;
    let worst = fit.iter().map(|(l, f)| (1200.0 * (f * (l + b / a) * a).log2()).abs()).fold(0.0, f64::max);
    println!("least squares: f1 ≈ {:.1} / (length + {:.2}), worst {worst:.1} ct", 1.0 / a, b / a);
    let t = BORE.resonance();
    println!("Bore::resonance (through the ends): {:.1} / (length + {:.2})", t.speed, t.end);
}
