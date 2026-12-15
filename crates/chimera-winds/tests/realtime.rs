//! The engine's real-time contract, kept by the instrument too: playing allocates nothing, the
//! output doesn't depend on how the host blocks it, and a drone holds at any device sample rate.
use chimera::analysis::pitch::{YinOpts, yin_pitch};
use chimera::anatomy::human::BodyMix;
use chimera_winds::didgeridoo::{Player, Stop};
use chimera_winds::rhythm::{BARS, Rhythm};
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

#[test]
fn playing_allocates_nothing() {
    let mut p = Player::new(FS, BodyMix::MALE);
    let mut out = vec![0.0f32; 4800];
    p.set_breath(1.0);
    p.render(&mut out);
    let before = allocs();
    // every control a host sends while it plays, between blocks of every size
    for i in 0..60 {
        p.set_drone(55.0 + 2.0 * i as f64);
        p.set_toot((i % 3) as f64 / 2.0);
        p.set_lip_ratio(0.6 + 0.01 * (i % 7) as f64);
        p.set_mouth((i % 5) as f64 / 4.0);
        p.set_stop(if i % 2 == 0 { Stop::Tip } else { Stop::Back }, (i % 4) as f64 / 3.0);
        p.set_breath(0.4 + 0.01 * i as f64);
        p.set_pressure(10.0 + 0.1 * i as f64);
        p.set_voice(if i % 2 == 0 { Some(110.0 + i as f64) } else { None });
        p.set_glide(0.01 * (i % 4) as f64);
        p.set_bend(1.0 + 0.02 * (i % 5) as f64 - 0.04);
        let n = (i * 37) % 997 + 1;
        p.render(&mut out[..n]);
        let _ = (p.lip_opening(), p.length(), p.lip_pressure(), p.lip_flow(), p.range());
    }
    // and a rhythm, which moves the breath, the tongue and the lips itself
    let mut rhythm = Rhythm::new(&BARS, 104.0);
    for i in 0..3000 {
        rhythm.play(&mut p, 1.0, 0.001);
        p.render(&mut out[..48]);
        if i == 1500 {
            rhythm.restart();
        }
    }
    assert_eq!(allocs() - before, 0, "allocations while playing");
}

/// One second of a performance whose controls land at the same samples whatever the blocks.
fn perform(block: usize) -> Vec<f32> {
    let mut p = Player::new(FS, BodyMix::MALE);
    let mut out = vec![0.0f32; FS as usize];
    for (i, part) in out.chunks_mut(12000).enumerate() {
        match i {
            0 => p.set_breath(1.0),
            1 => {
                p.set_glide(0.05);
                p.set_drone(98.0);
                p.set_mouth(0.9);
            }
            2 => {
                p.set_toot(1.0);
                p.set_bend(1.06);
            }
            _ => {
                p.set_voice(Some(146.8));
                p.set_breath(0.7);
            }
        }
        for b in part.chunks_mut(block) {
            p.render(b);
        }
    }
    out
}

#[test]
fn the_output_is_independent_of_block_size() {
    let reference = perform(4096);
    for block in [1, 7, 64, 333] {
        let other = perform(block);
        let first = reference.iter().zip(&other).position(|(a, b)| a.to_bits() != b.to_bits());
        assert!(first.is_none(), "blocks of {block} differ from blocks of 4096 from sample {first:?}");
    }
}

#[test]
fn a_drone_holds_at_every_device_rate() {
    for fs in [16000.0, 22050.0, 32000.0, 44100.0, 48000.0, 88200.0, 96000.0, 192000.0] {
        let mut p = Player::new(fs, BodyMix::MALE);
        p.set_glide(0.0);
        p.set_drone(73.42);
        p.set_breath(1.0);
        let mut out = vec![0.0f32; (1.5 * fs) as usize];
        for b in out.chunks_mut(256) {
            p.render(b);
        }
        assert!(out.iter().all(|x| x.is_finite()), "{fs} Hz: not finite");
        let tail: Vec<f64> = out[out.len() - (0.5 * fs) as usize..].iter().map(|&x| x as f64).collect();
        let rms = (tail.iter().map(|x| x * x).sum::<f64>() / tail.len() as f64).sqrt();
        assert!(rms > 0.05, "{fs} Hz: rms {rms}");
        let f = yin_pitch(&tail[tail.len() - (0.2 * fs) as usize..], fs, YinOpts { min_f0: Some(25.0), max_f0: Some(1000.0), threshold: Some(0.2) }).f0;
        let cents = 1200.0 * (f / 73.42).log2();
        assert!(cents.abs() < 15.0, "{fs} Hz: the D2 drone sounds at {f:.2} Hz ({cents:+.1} ct)");
    }
}
