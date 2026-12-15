//! One key held on the plugin's instrument, as a host would play it, to listen to: the plugin as
//! it loads (Rhythm on), or with `still` a drone held still. Writes raw 32-bit floats, mono,
//! 48 kHz.
//!
//! `cargo run --release -p chimera-winds-plugin --example hold -- out.f32 [seconds] [note] [bpm] [still]`
use chimera_winds_plugin::core::{Core, Event, Settings, TEMPO};

const FS: f64 = 48000.0;

fn main() {
    let path = std::env::args().nth(1).expect("a path");
    let arg = |n: usize, d: f64| std::env::args().nth(n).and_then(|s| s.parse().ok()).unwrap_or(d);
    let (secs, note, bpm) = (arg(2, 16.0), arg(3, 38.0), arg(4, TEMPO as f64));
    let still = std::env::args().nth(5).as_deref() == Some("still");
    let settings = Settings { rhythm: !still, tempo: bpm as f32, ..Settings::default() };
    let mut core = Core::new(FS, &settings);
    core.apply(&settings);
    core.event(Event::NoteOn { note: note as u8, velocity: 0.8 });
    let held = ((secs - 1.0) * FS) as usize;
    let mut out = vec![0.0f32; (secs * FS) as usize];
    let (playing, after) = out.split_at_mut(held);
    for block in playing.chunks_mut(512) {
        core.render(block);
    }
    core.event(Event::NoteOff { note: note as u8 });
    for block in after.chunks_mut(512) {
        core.render(block);
    }
    let mut b = Vec::new();
    for v in &out {
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).unwrap();
}
