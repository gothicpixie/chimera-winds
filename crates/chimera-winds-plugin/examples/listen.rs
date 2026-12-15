//! Offline replay of the fixed lab MIDI schedule, at 48 kHz.
use chimera_winds_plugin::{
    core::Event,
    harp::{Harp, HarpParams},
};
fn main() {
    for (mode, name) in ["original", "fixed", "neural"].iter().enumerate() {
        if std::env::args().nth(1).is_some_and(|n| n != *name) {
            continue;
        }
        let mut s = HarpParams::default().settings(None);
        s.response = mode as i32;
        s.connected = false;
        let play = |file: String, events: Vec<(usize, Event)>, end: usize| {
            let mut harp = Harp::new(48000., &s);
            let mut y = vec![0f32; 48 * end];
            let mut pos = 0;
            for (ms, e) in events {
                harp.render(&mut y[pos..ms * 48]);
                pos = ms * 48;
                harp.event(e);
            }
            harp.render(&mut y[pos..]);
            assert!(y.iter().all(|v| v.is_finite() && v.abs() < 1.));
            std::fs::write(
                file,
                y.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
            )
            .unwrap();
        };
        let on = |note, v: u8| Event::NoteOn {
            note,
            velocity: v as f32 / 127.,
        };
        let off = |note| Event::NoteOff { note };
        let mut e = vec![(200, on(71, 103))];
        for k in 1..=20 {
            e.push((
                740 + k * 10,
                Event::Bend((8192 - 8192 * k / 20) as f32 / 16384.),
            ));
        }
        e.extend([
            (1400, off(71)),
            (1400, Event::Bend(0.5)),
            (1400, on(72, 110)),
            (2000, off(72)),
        ]);
        let mut t = 2200;
        for (n, d, c) in [
            (67, 320, 0),
            (70, 160, 35),
            (71, 160, 70),
            (74, 360, 95),
            (72, 280, 60),
            (71, 160, 30),
            (69, 160, 0),
            (67, 720, 100),
        ] {
            e.push((
                t,
                Event::Control {
                    cc: 1,
                    value: c as f32 / 127.,
                },
            ));
            e.push((t, on(n, 102)));
            t += d;
            e.push((t, off(n)));
            t += 25;
        }
        play(format!("{name}.raw"), e, 5920);
        for note in [64, 79, 88] {
            for v in [49, 102] {
                play(
                    format!("{name}-{note}-{v}.raw"),
                    vec![(0, on(note, v)), (480, off(note))],
                    700,
                );
            }
        }
    }
}
