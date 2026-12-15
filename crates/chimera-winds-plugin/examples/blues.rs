//! Offline replay of the fixed lab MIDI schedule, at 48 kHz.
use chimera_winds_plugin::{
    core::Event,
    harp::{Harp, HarpParams},
};
fn main() {
    let mode = 4;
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

    let mut events = Vec::new();
    for l in std::fs::read_to_string("blues.txt").unwrap().lines() {
        let a: Vec<usize> = l.split_whitespace().map(|v| v.parse().unwrap()).collect();
        let n = a[2] as u8;
        let v = a[3];
        events.push((
            a[0],
            match a[1] {
                0 => off(n),
                1 => on(n, v as u8),
                2 => Event::Control {
                    cc: n,
                    value: v as f32 / 127.,
                },
                3 => Event::Bend(v as f32 / 16384.),
                _ => unreachable!(),
            },
        ));
    }
    play("blues.raw".into(), events, 20000);
}
