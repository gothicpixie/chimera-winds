//! The real-time contract through the plugin's instrument: the host's events and parameters
//! allocate nothing, and the output doesn't depend on how the host blocks it, falling asleep and
//! waking included.
use chimera_winds_plugin::core::{Core, Event, Settings};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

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

fn allocs() -> usize {
    ALLOCS.with(|n| n.get())
}

const FS: f64 = 48000.0;

/// What happens when in a performance (samples): events, and parameters the host changed.
#[derive(Clone, Copy, Debug)]
enum Cue {
    Event(Event),
    Apply(Settings),
}

/// Four and a half seconds: a phrase with a slide, the wheels, the pedal, the controllers and
/// the parameters, a silence long enough to sleep in, and a note that wakes it.
fn script() -> Vec<(usize, Cue)> {
    let s = Settings::default();
    let at = |t: f64| (t * FS) as usize;
    vec![
        (at(0.01), Cue::Event(Event::NoteOn { note: 38, velocity: 0.8 })),
        (at(0.30), Cue::Event(Event::Control { cc: 74, value: 0.9 })),
        (at(0.45), Cue::Event(Event::NoteOn { note: 45, velocity: 0.3 })),
        (at(0.70), Cue::Event(Event::Bend(0.8))),
        (at(0.71), Cue::Event(Event::Bend(0.9))),
        (at(0.90), Cue::Event(Event::Control { cc: 1, value: 0.8 })),
        (at(1.10), Cue::Event(Event::Pressure(0.6))),
        (at(1.20), Cue::Apply(Settings { breath: 18.0, glide: 0.2, ..s })),
        (at(1.30), Cue::Event(Event::Control { cc: 1, value: 0.1 })),
        (at(1.40), Cue::Event(Event::Control { cc: 64, value: 1.0 })),
        (at(1.50), Cue::Event(Event::NoteOff { note: 45 })),
        (at(1.60), Cue::Event(Event::NoteOff { note: 38 })),
        (at(1.70), Cue::Event(Event::Control { cc: 11, value: 0.5 })),
        (at(1.90), Cue::Event(Event::Control { cc: 64, value: 0.0 })),
        (at(4.20), Cue::Event(Event::NoteOn { note: 50, velocity: 1.0 })),
    ]
}

/// The performance as a host gives it: blocks of `block`, each split at the cues within it.
fn perform(block: usize) -> (Vec<f32>, bool) {
    let mut c = Core::new(FS, &Settings::default());
    let mut out = vec![0.0f32; (4.5 * FS) as usize];
    let cues = script();
    let mut next = 0;
    let mut slept = false;
    let mut start = 0;
    while start < out.len() {
        let end = (start + block).min(out.len());
        let mut at = start;
        while next < cues.len() && cues[next].0 < end {
            let t = cues[next].0;
            c.render(&mut out[at..t]);
            at = t;
            match cues[next].1 {
                Cue::Event(e) => c.event(e),
                Cue::Apply(s) => c.apply(&s),
            }
            next += 1;
        }
        c.render(&mut out[at..end]);
        slept |= c.asleep();
        start = end;
    }
    (out, slept)
}

#[test]
fn the_output_is_independent_of_block_size() {
    let (reference, slept) = perform(4096);
    assert!(slept, "the silence is long enough to sleep in");
    assert!(reference.iter().all(|x| x.is_finite()));
    for block in [1, 7, 64, 333] {
        let (other, _) = perform(block);
        let first = reference.iter().zip(&other).position(|(a, b)| a.to_bits() != b.to_bits());
        assert!(first.is_none(), "blocks of {block} differ from blocks of 4096 from sample {first:?}");
    }
}

#[test]
fn playing_allocates_nothing() {
    let mut c = Core::new(FS, &Settings::default());
    let mut out = vec![0.0f32; 4800];
    c.event(Event::NoteOn { note: 38, velocity: 1.0 });
    c.render(&mut out);
    let before = allocs();
    for i in 0..300u32 {
        let v = (i % 11) as f32 / 10.0;
        let e = match i % 12 {
            0 => Event::NoteOn { note: 30 + (i % 40) as u8, velocity: v },
            1 => Event::NoteOff { note: 30 + ((i + 7) % 40) as u8 },
            2 => Event::Bend(v),
            3 => Event::Pressure(v),
            4 => Event::Control { cc: 1, value: v },
            5 => Event::Control { cc: 2, value: 0.5 + v / 2.0 },
            6 => Event::Control { cc: 11, value: 0.5 + v / 2.0 },
            7 => Event::Control { cc: 64, value: v },
            8 => Event::Control { cc: 74, value: v },
            9 => Event::Control { cc: 121, value: 0.0 },
            10 => Event::AllOff,
            _ => Event::Control { cc: 7, value: v },
        };
        c.event(e);
        if i % 5 == 0 {
            c.apply(&Settings { breath: 8.0 + v * 12.0, mouth: v, toot: i % 2 == 0, glide: 0.01 + v, bend_range: (i % 13) as f32, rhythm: i % 3 != 0, tempo: 60.0 + 140.0 * v });
        }
        if i % 50 == 0 {
            c.reset();
        }
        let n = (i as usize * 37) % 997 + 1;
        c.render(&mut out[..n]);
    }
    assert_eq!(allocs() - before, 0, "allocations while playing");
}

#[cfg(feature = "harmonica")]
#[test]
fn harmonica_performance_is_allocation_free_and_block_independent() {
    use chimera_winds_plugin::harp::HarpParams;
    #[cfg(feature = "harmonica-v1")]
    use chimera_winds_plugin::harp::Tuned as Harp;
    #[cfg(not(feature = "harmonica-v1"))]
    use chimera_winds_plugin::harp::Harp;
    fn play(block: usize, motor: bool) -> Vec<f32> {
        let mut s = HarpParams::default().settings(None);
        #[cfg(feature = "harmonica-v1")]
        { s.d_harp = motor; }
        s.motor = motor;
        s.feel = 1.;
        s.flow = 1.;
        s.arc = 1.;
        s.response = 2;
        s.phrasing = 1.;
        s.independence = 1.;
        s.tract = 1.;
        let mut harp = Harp::new(FS, &s);
        let mut audio = vec![0.; 96000];
        let before = allocs();
        for (i, part) in audio.chunks_mut(12000).enumerate() {
            match i {
                0 => harp.event(Event::NoteOn { note: 67, velocity: 0.8 }),
                1 => {
                    harp.event(Event::Bend(0.));
                    harp.event(Event::NoteOn {note:60,velocity:0.8});
                    harp.event(Event::NoteOn {note:72,velocity:0.8});
                }
                2 => { s.spread = 0.7; harp.apply(&s); }
                3 => harp.reset(),
                4 => harp.event(Event::NoteOn {note:60,velocity:0.7}),
                5 => {
                    harp.event(Event::NoteOff {note:60});
                    harp.event(Event::NoteOn {note:76,velocity:0.7});
                },
                6 => harp.event(Event::NoteOff {note:76}),
                7 => harp.event(Event::NoteOn { note: 72, velocity: 0.9 }),
                _ => {}
            }
            for chunk in part.chunks_mut(block) {
                harp.apply(&s);
                harp.render(chunk);
            }
        }
        assert_eq!(allocs(), before);
        assert!(audio[84000..].iter().any(|x| x.abs() > 0.01));
        audio
    }
    assert_eq!(play(64, false), play(513, false));
    assert_eq!(play(64, true), play(513, true));
}
