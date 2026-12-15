//! Offline replay of the fixed lab MIDI schedule, at 48 kHz.
use chimera_winds_plugin::{
    core::Event,
    harp::{Harp, HarpParams},
};
fn main() {
    for (mode, name) in ["single", "connected", "phrase", "reeds", "tract"]
        .iter()
        .enumerate()
    {
        if std::env::args().nth(1).is_some_and(|n| n != *name) {
            continue;
        }
        let mut s = HarpParams::default().settings(None);
        s.connected = mode > 0;
        s.phrasing = if mode >= 2 { 1. } else { 0. };
        s.independence = if mode >= 3 { 1. } else { 0. };
        s.tract = if mode == 4 { 1. } else { 0. };
        s.response = 0;
        let play = |file: String, events: Vec<(usize, Event)>, end: usize| {
            let mut harp = Harp::new(48000., &s);
            let mut y = vec![0f32; 48 * end];
            let mut pos = 0;
            let mut trace = String::new();
            let mut block = |harp: &mut Harp, pos: &mut usize, stop: usize| {
                use std::fmt::Write;
                while *pos < stop {
                    let next = stop.min((*pos / 800 + 1) * 800);
                    harp.render(&mut y[*pos..next]);
                    *pos = next;
                    if mode == 4 && next % 800 == 0 {
                        let (a, r) = harp.snapshot();
                        writeln!(trace, "[{a:?},{r:?}]").unwrap();
                    }
                }
            };
            for (ms, e) in events {
                block(&mut harp, &mut pos, ms * 48);
                harp.event(e);
            }
            block(&mut harp, &mut pos, end * 48);
            if mode == 4 {
                std::fs::write(format!("{file}.jsonl"), trace).unwrap();
            }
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
        let mut chords = Vec::new();
        for (t, n, d) in [
            (100, 60, 1240),
            (320, 64, 530),
            (550, 67, 570),
            (1120, 72, 220),
            (1590, 62, 1050),
            (1740, 67, 900),
            (1890, 71, 750),
            (2180, 74, 460),
            (2900, 60, 340),
            (3265, 72, 400),
            (3690, 64, 320),
            (4035, 67, 440),
            (4500, 72, 600),
            (4500, 60, 600),
        ] {
            chords.push((t, on(n, 99)));
            chords.push((t + d, off(n)));
        }
        chords.sort_by_key(|v| v.0);
        play(format!("{name}-comb.raw"), chords, 5900);
        let mut line = Vec::new();
        for (t, n, d, v) in [
            (100, 67, 385, 104),
            (460, 71, 220, 86),
            (655, 74, 465, 110),
            (1100, 71, 240, 89),
            (1320, 69, 215, 82),
            (1510, 67, 750, 100),
            (2460, 60, 850, 95),
            (2464, 64, 510, 95),
            (2468, 67, 840, 95),
            (3500, 72, 370, 99),
            (3850, 76, 245, 84),
            (4075, 79, 650, 110),
        ] {
            line.push((t, on(n, v)));
            line.push((t + d, off(n)));
        }
        line.sort_by_key(|v| v.0);
        play(format!("{name}-line.raw"), line, 5700);
        // Keep 1 blow sounding as two other holes open and close.
        let mut held = Vec::new();
        for (t, n, d, v) in [
            (100, 60, 2500, 99),
            (590, 64, 1540, 99),
            (1100, 67, 520, 99),
            (2860, 62, 2120, 99),
            (3300, 74, 1200, 99),
            (3680, 67, 440, 99),
        ] {
            held.push((t, on(n, v)));
            held.push((t + d, off(n)));
        }
        held.sort_by_key(|e| e.0);
        play(format!("{name}-held.raw"), held, 5700);
    }
}
