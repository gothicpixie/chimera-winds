//! C Richter fingerings and the real-time contract of the harmonica player.
use chimera::anatomy::human::BodyMix;
use chimera_winds::harmonica::{
    Direction::{Blow, Draw},
    Embouchure, Fingering, Player,
};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

const FS: f64 = 48000.0;

#[test]
fn the_ten_holes_and_their_ordinary_bends() {
    for (direction, notes, bends) in [
        (Blow, [60, 64, 67, 72, 76, 79, 84, 88, 91, 96], [0, 0, 0, 0, 0, 0, 0, 1, 1, 2]),
        (Draw, [62, 67, 71, 74, 77, 81, 83, 86, 89, 93], [1, 2, 3, 1, 0, 1, 0, 0, 0, 0]),
    ] {
        for hole in [0, 11, u8::MAX] {
            assert!(Fingering::new(hole, direction).is_none());
        }
        for (i, (note, bend)) in notes.into_iter().zip(bends).enumerate() {
            let hole = (i + 1) as u8;
            let f = Fingering::new(hole, direction).unwrap();
            assert_eq!(f.hole, hole);
            assert_eq!(f.direction, direction);
            assert_eq!(f.bend, 0.0);
            assert_eq!(f.midi(), note as f64);
            assert_eq!(f.max_bend(), bend as f64);
        }
    }
}

#[test]
fn midi_picks_a_playable_reed_and_preserves_the_requested_pitch() {
    for note in 0..=127 {
        let playable = matches!(note, 60..=62 | 64..=74 | 76..=77 | 79..=81 | 83..=84 | 86..=91 | 93..=96);
        let found = Fingering::from_midi(note);
        assert_eq!(found.is_some(), playable, "MIDI {note}");
        if let Some(f) = found {
            assert!((0.0..=f.max_bend()).contains(&f.bend));
            assert_eq!(f.midi(), note as f64);
        }
    }
    // Keep the low G on the draw side so the phrase can bend into it.
    for (note, hole, direction, bend) in [
        (67, 2, Draw, 0.0),
        (69, 3, Draw, 2.0),
        (70, 3, Draw, 1.0),
        (72, 4, Blow, 0.0),
        (74, 4, Draw, 0.0),
    ] {
        let f = Fingering::from_midi(note).unwrap();
        assert_eq!((f.hole, f.direction, f.bend), (hole, direction, bend));
    }
}

struct Counting;

thread_local! {
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ALLOCS.with(|n| n.set(n.get() + 1));
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ALLOCS.with(|c| c.set(c.get() + 1));
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static A: Counting = Counting;

#[test]
fn changing_reeds_and_playing_allocate_nothing() {
    let mut p = Player::new(FS, BodyMix::MALE);
    let mut out = [0.0; 503];
    let before = ALLOCS.with(Cell::get);
    let starting_flow = p.flow();
    for hole in 1..=10 {
        for direction in [Blow, Draw] {
            let f = Fingering::new(hole, direction).unwrap();
            p.play(f);
            p.set_breath(0.78);
            for j in 0..4 {
                let v = j as f64 / 3.0;
                p.set_bend(f.max_bend() * v);
                p.set_mouth(1.0 - v);
                p.set_cup(v);
                p.set_spread(v);
                p.set_lips(v, 1. - v);
                p.set_tongue_width(1. - v);
                p.set_blade(v, 1. - v);
                if hole == 4 {
                    let oct = Embouchure::new(1, 4).unwrap().block(2, 3).unwrap();
                    p.play_chord(f, oct, v).unwrap();
                }
                p.render(&mut out[..1 + j * 167]);
                assert!(p.flow().is_finite());
            }
        }
    }
    p.set_breath(0.0);
    p.render(&mut out);
    assert_eq!(ALLOCS.with(Cell::get) - before, 0);
    assert!(starting_flow.abs() < 0.0001, "start: {starting_flow}");
}

fn phrase(block: usize) -> Vec<f32> {
    let mut p = Player::new(FS, BodyMix::MALE);
    let mut out = vec![0.0; 5 * 4800];
    for (i, section) in out.chunks_mut(4800).enumerate() {
        match i {
            0 => {
                p.play(Fingering::new(4, Draw).unwrap());
                p.set_breath(0.8);
            }
            1 => {
                let span = Embouchure::new(1, 4).unwrap().block(2, 3).unwrap();
                p.play_chord(Fingering::new(4, Draw).unwrap(), span, 1.).unwrap();
                p.set_lips(0.73, 0.45);
                p.set_bend(0.09);
            }
            2 => {
                p.play(Fingering::new(4, Blow).unwrap());
                p.set_cup(0.7);
                p.set_mouth(0.75);
            }
            3 => {
                p.play(Fingering::from_midi(70).unwrap());
                p.set_spread(0.3);
            }
            _ => p.set_breath(0.0),
        }
        for chunk in section.chunks_mut(block) {
            p.render(chunk);
        }
    }
    out
}

#[test]
fn note_changes_bends_and_release_are_independent_of_block_size() {
    let reference = phrase(4096);
    assert!(reference.iter().any(|x| x.abs() > 1e-4));
    for block in [1, 7, 64, 333] {
        let other = phrase(block);
        let first = reference.iter().zip(&other).position(|(a, b)| a.to_bits() != b.to_bits());
        assert!(first.is_none(), "blocks of {block} differ from 4096 from sample {first:?}");
    }
}

#[test]
fn the_extreme_holes_stay_finite_and_the_reeds_fall_quiet() {
    for fs in [16000.0, 44100.0, FS, 96000.0, 192000.0] {
        let mut p = Player::new(fs, BodyMix::MALE);
        let mut out = vec![0.0; (0.08 * fs) as usize];
        for hole in [1, 10] {
            for direction in [Blow, Draw] {
                let f = Fingering::new(hole, direction).unwrap();
                p.play(f);
                p.set_bend(f.max_bend());
                p.set_breath(1.0);
                p.render(&mut out);
                assert!(out.iter().all(|x| x.is_finite()), "{fs} Hz, hole {hole}");
                assert!(p.flow().is_finite());
            }
        }
        p.set_breath(0.0);
        for _ in 0..8 {
            p.render(&mut out);
            assert!(out.iter().all(|x| x.is_finite()));
        }
        let peak = out.iter().fold(0.0f32, |a, x| a.max(x.abs()));
        assert!(peak < 1e-4, "{fs} Hz: peak {peak} after release");
    }
}

// Check the radiated signal, not the fingering table or the pair's clock.
// A full cycle gives the same waveform even if an overtone is strongest.
fn measure(y: &[f32], fs: f64, note: f64) -> (f64, f64) {
    let period = fs / (440. * 2f64.powf((note - 69.) / 12.));
    let error = |delay: usize| -> f64 {
        let n = y.len() - delay;
        y[..n]
            .iter()
            .zip(&y[delay..])
            .map(|(a, b)| f64::from(*a - *b).powi(2))
            .sum::<f64>()
            / n as f64
    };
    let center = ((period * 0.91) as usize..=(period * 1.09).ceil() as usize)
        .min_by(|&a, &b| error(a).total_cmp(&error(b)))
        .unwrap();
    let (l, c, r) = (error(center - 1), error(center), error(center + 1));
    let fit = center as f64 + 0.5 * (l - r) / (l - 2. * c + r);
    let power = y.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / y.len() as f64;
    assert!(c < power * 0.54, "weak pitch at MIDI {note}, residual {}", c / power);
    (1200. * (period / fit).log2(), 10. * power.log10())
}

#[test]
fn both_plates_speak_in_tune_and_air_reverses() {
    check_both_plates(0.);
}

#[test]
fn independent_reeds_preserve_pitch_and_flow_on_both_plates() {
    check_both_plates(1.);
}

fn check_both_plates(independence:f64) {
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_independence(independence);
    let mut out = vec![0.; (FS * 0.34) as usize];
    let (mut quiet, mut loud) = (0_f64, -120_f64);
    for hole in 1..=10 {
        for dir in [Blow, Draw] {
            let mut f = Fingering::new(hole, dir).unwrap();
            for down in 0..=f.max_bend() as u8 {
                f.bend = f64::from(down);
                p.play(f);
                p.set_breath(0.83);
                p.render(&mut out);
                let (cents, db) = measure(&out[out.len() / 2..], FS, f.midi());
                assert!(cents.abs() < 13., "{f:?} off by {cents:0.2} cents");
                assert!(
                    if dir == Blow { p.flow() > 0. } else { p.flow() < 0. },
                    "{f:?} flow {}",
                    p.flow()
                );
                assert!((-38.0..-5.0).contains(&db), "{f:?} level {db}");
                if down == 0 {
                    quiet = quiet.min(db);
                    loud = loud.max(db);
                }
            }
        }
    }
    assert!(loud - quiet < 6., "straight notes range from {quiet:0.1} to {loud:0.1} dB");
}

#[test]
fn hands_and_tongue_color_the_note_and_breath_drives_it() {
    let mut p = Player::new(FS, BodyMix::MALE);
    p.play(Fingering::from_midi(67).unwrap());
    let mut buf = vec![0.; (FS * 0.5) as usize];
    p.render(&mut buf);
    let silent = buf.iter().fold(0_f32, |m, x| m.max(x.abs()));
    assert!(silent < 0.0001, "initial peak {silent}");
    p.set_breath(0.84);
    let mut listen = |cup, mouth, breath| {
        let mut head = p.clone();
        head.set_cup(cup);
        head.set_mouth(mouth);
        head.set_breath(breath);
        head.render(&mut buf);
        buf[buf.len() / 2..].to_vec()
    };
    let plain = listen(0., 0.5, 0.84);
    let diff = |x: &[f32]| {
        x.iter().zip(&plain).map(|(a, b)| (a - b) * (a - b)).sum::<f32>() / plain.iter().map(|v| v * v).sum::<f32>()
    };
    assert!(diff(&listen(1., 0.5, 0.84)) > 0.05);
    assert!(diff(&listen(0., 0.0, 0.84)) > 0.001);
    let soft = listen(0., 0.5, 0.34);
    assert!(measure(&soft, FS, 67.).1 < measure(&plain, FS, 67.).1 - 4.);
}

#[test]
fn spans_stay_on_the_comb_and_cannot_hide_the_lead() {
    for (a, b) in [(0, 1), (9, 11), (3, 2), (1, 6)] {
        assert!(Embouchure::new(a, b).is_none());
    }
    let open = Embouchure::new(1, 4).unwrap();
    for (a, b) in [(0, 2), (4, 5), (2, 1), (1, 4)] {
        assert!(open.block(a, b).is_none());
    }
    let split = open.block(2, 3).unwrap();
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_breath(0.84);
    let mut before = p.clone();
    for hole in [2, 3, 5] {
        assert!(p.play_chord(Fingering::new(hole, Draw).unwrap(), split, 1.).is_err());
    }
    let (mut a, mut b) = ([0.; 4096], [0.; 4096]);
    p.render(&mut a);
    before.render(&mut b);
    assert_eq!(a, b);
}

// Measure actual sound at each reed's pitch, including the two inner notes
// of a draw chord. These are not harmonics of the exposed octave.
fn band(x: &[f32], hz: f64) -> f64 {
    let mut peak = 0f64;
    for bin in -3..=3 {
        let (mut re, mut im) = (0., 0.);
        for (i, &v) in x.iter().enumerate() {
            let angle = std::f64::consts::TAU * i as f64;
            let w = 1. - (angle / x.len() as f64).cos();
            let (s, c) = (angle * (hz + bin as f64) / FS).sin_cos();
            re += w * c * f64::from(v);
            im += w * s * f64::from(v);
        }
        peak = peak.max(re.hypot(im) / x.len() as f64);
    }
    peak
}

#[test]
fn the_tongue_hides_the_middle_reeds_and_can_lift_on_one_draw() {
    let mut p = Player::new(FS, BodyMix::MALE);
    let lead = Fingering::new(4, Draw).unwrap();
    let span = Embouchure::new(1, 4).unwrap().block(2, 3).unwrap();
    p.set_breath(0.85);
    let mut segment = |seal, width| {
        p.play_chord(lead, span, seal).unwrap();
        p.set_tongue_width(width);
        let mut x = vec![0.; 16800];
        p.render(&mut x);
        assert!(p.flow() < 0.);
        [293.66, 392., 493.88, 587.33].map(|hz| band(&x[7200..], hz))
    };
    let split = segment(1., 1.);
    let lifted = segment(0., 1.);
    let narrow = segment(1., 0.);
    for i in [0, 3] {
        assert!(split[i] > 0.006, "missing octave reed {split:?}");
    }
    for i in [1, 2] {
        assert!(
            lifted[i] > 0.005 && lifted[i] > split[i] * 15.,
            "missing chord {lifted:?} vs {split:?}"
        );
        assert!(narrow[i] > split[i] * 8., "narrow {narrow:?} vs {split:?}");
    }
    p.play(lead);
    let mut x = vec![0.; 16800];
    p.render(&mut x);
    assert!(band(&x[7200..], 293.66) < split[0] * 0.05);
}

#[test]
fn blocked_reeds_release_with_the_lips_and_blade_at_extremes() {
    for body in [BodyMix::MALE, BodyMix::FEMALE, BodyMix::CHILD] {
        let mut p = Player::new(FS, body);
        let mut x = [0.; 4800];
        for (i, (dir, vowel, round, curl, hollow)) in [
            (Draw, 0.5, 0.5, 0., 0.),
            (Blow, 0., 1., 1., 0.),
            (Draw, 1., 0., 0., 1.),
            (Blow, 1., 1., 1., 1.),
        ]
        .into_iter()
        .enumerate()
        {
            let f = Fingering::new(4, dir).unwrap();
            let shape = Embouchure::new(1, 4).unwrap().block(2, 3).unwrap();
            p.play_chord(f, shape, 1.).unwrap();
            p.set_mouth(vowel);
            p.set_lips(round, round);
            p.set_blade(curl, hollow);
            p.set_breath(0.81);
            for _ in 0..2 {
                p.render(&mut x);
                assert!(x.iter().all(|s| s.is_finite()));
            }
            p.set_breath(0.);
            for _ in 0..7 {
                p.render(&mut x);
            }
            let peak = x.iter().fold(0f32, |m, v| m.max(v.abs()));
            assert!(peak < 0.0001, "{body:?} shape {i} peak {peak}");
        }
    }
}
