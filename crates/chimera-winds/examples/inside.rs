//! Play one held drone and write what happens at the lips, a row per output sample: the lips'
//! opening (cm²), the flow through them (cm³/s), the pressure behind them in the mouth and in
//! front of them in the bore (dyn/cm²), and the output.
//!
//! `cargo run --release -p chimera-winds --example inside -- out.csv [drone Hz] [seconds] [breath] [toot] [mouth]`
use chimera::anatomy::human::BodyMix;
use chimera_winds::didgeridoo::Player;
use std::io::Write;

const FS: f64 = 48000.0;

fn arg(i: usize, default: f64) -> f64 {
    std::env::args().nth(i).and_then(|s| s.parse().ok()).unwrap_or(default)
}

fn main() {
    let path = std::env::args().nth(1).expect("a path for the CSV");
    let (drone, secs, breath, toot, mouth) = (arg(2, 73.42), arg(3, 2.0), arg(4, 1.0), arg(5, 0.0), arg(6, 0.5));
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_drone(drone);
    p.set_toot(toot);
    p.set_mouth(mouth);
    p.set_breath(breath);
    let mut f = std::io::BufWriter::new(std::fs::File::create(&path).expect("the CSV"));
    writeln!(f, "opening,flow,mouth,bore,out").unwrap();
    let mut o = [0.0f32; 1];
    for _ in 0..(secs * FS) as usize {
        p.render(&mut o);
        let (opening, flow, mouth, bore) = p.lip_state();
        writeln!(f, "{:.6},{:.3},{:.2},{:.2},{:.7}", opening, flow, mouth, bore, o[0]).unwrap();
    }
}
