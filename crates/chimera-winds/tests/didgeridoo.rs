//! The didgeridoo as an instrument: its drones are in tune across its range and at any breath, at
//! an even level and as bright as a recorded one, the tongue moves whole bands of the drone without
//! moving its pitch, and tightened lips toot on the bore's second resonance.
use chimera::analysis::pitch::{YinOpts, yin_pitch};
use chimera::anatomy::human::BodyMix;
use chimera::math::{PI, cos, pow, sin};
use chimera_winds::didgeridoo::{BORE, Bore, EMBOUCHURE, Embouchure, Player, THROAT};

const FS: f64 = 48000.0;

/// `seconds` of a player holding a drone (Hz), lips at `toot`, tongue at `mouth`, at full breath.
fn drone(hz: f64, toot: f64, mouth: f64, seconds: f64) -> (Player, Vec<f64>) {
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_glide(0.0);
    p.set_drone(hz);
    p.set_toot(toot);
    p.set_mouth(mouth);
    p.set_breath(1.0);
    let out = play(&mut p, seconds);
    (p, out)
}

fn play(p: &mut Player, seconds: f64) -> Vec<f64> {
    let mut out = vec![0.0f32; (seconds * FS) as usize];
    for block in out.chunks_mut(128) {
        p.render(block);
    }
    out.iter().map(|&x| x as f64).collect()
}

/// The last `seconds` of it.
fn tail(x: &[f64], seconds: f64) -> &[f64] {
    &x[x.len() - (seconds * FS) as usize..]
}

/// The pitch of its last 200 ms. The threshold is tight: with the tongue forward a band near
/// 2 kHz is as strong as the fundamental, and a looser one takes a lag that only that band repeats
/// at (0.13 against the true period's 0.00) for the period.
fn pitch(x: &[f64]) -> f64 {
    yin_pitch(tail(x, 0.2), FS, YinOpts { min_f0: Some(25.0), max_f0: Some(1000.0), threshold: Some(0.05) }).f0
}

/// The level (dB) of the harmonics of `f0` from `lo` to `hi` Hz against all of them below 8 kHz.
fn band(x: &[f64], f0: f64, lo: f64, hi: f64) -> f64 {
    let h = harmonics(x, f0, (8000.0 / f0) as usize);
    let power = |d: &f64| pow(10.0, d / 10.0);
    let within: f64 = h.iter().enumerate().filter(|(k, _)| (*k as f64 + 1.0) * f0 >= lo && (*k as f64 + 1.0) * f0 < hi).map(|(_, d)| power(d)).sum();
    10.0 * (within / h.iter().map(power).sum::<f64>()).log10()
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

/// Levels (dB) of the first `n` harmonics of `f0`, Hann-windowed over `x`.
fn harmonics(x: &[f64], f0: f64, n: usize) -> Vec<f64> {
    let len = x.len() as f64;
    (1..=n)
        .map(|k| {
            let w = 2.0 * PI * k as f64 * f0 / FS;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, v) in x.iter().enumerate() {
                let hann = 0.5 - 0.5 * cos(2.0 * PI * i as f64 / len);
                re += v * hann * cos(w * i as f64);
                im -= v * hann * sin(w * i as f64);
            }
            10.0 * (re * re + im * im + 1e-30).log10()
        })
        .collect()
}

#[test]
fn the_bores_first_resonance_is_a_line_in_its_length() {
    // `Bore::resonance` draws it through the ends; between them it holds within a cent
    let line = BORE.resonance();
    for i in 1..6 {
        let length = BORE.min_length + (BORE.max_length - BORE.min_length) * i as f64 / 6.0;
        let f = BORE.first_resonance(length);
        assert!(cents(line.hz(length), f).abs() < 1.0, "{length} cm: the line says {} Hz, the network {f} Hz", line.hz(length));
    }
}

#[test]
fn drones_are_in_tune_across_the_range() {
    let (lo, hi) = Player::new(FS, BodyMix::MALE).range();
    // A1 and F♯3 are in it, and G3 is more than a quarter tone past its top, so a keyboard folds
    // G3 down an octave where it would otherwise play flat
    assert!(lo < 55.0 && hi > 185.0 && hi < 196.0 / pow(2.0, 50.0 / 1200.0), "the bore reaches {lo}–{hi} Hz");
    for hz in [lo * 1.01, 61.74, 73.42, 98.0, 130.81, hi * 0.99] {
        let (_, out) = drone(hz, 0.0, 0.5, 1.5);
        let f = pitch(&out);
        assert!(cents(f, hz).abs() < 10.0, "a {hz:.2} Hz drone sounds at {f:.2} Hz ({:+.1} ct)", cents(f, hz));
    }
}

#[test]
fn the_level_holds_across_the_range() {
    // unmatched, the shortest bore's drone is 13 dB louder than the longest's
    let level = |hz: f64| 20.0 * rms(tail(&drone(hz, 0.0, 0.5, 1.5).1, 0.5)).log10();
    let (lo, hi) = Player::new(FS, BodyMix::MALE).range();
    let (low, mid, high) = (level(lo * 1.01), level(73.42), level(hi * 0.99));
    assert!((low - mid).abs() < 4.0 && (high - mid).abs() < 4.0, "levels {low:.1} / {mid:.1} / {high:.1} dB");
}

#[test]
fn the_drone_holds_its_pitch_whatever_the_breath() {
    // held lips: the player sets the pitch, and blowing harder or softer doesn't move it
    for (pressure, breath) in [(8.0, 1.0), (14.0, 0.6), (14.0, 1.0), (20.0, 1.0), (28.0, 1.0)] {
        let mut p = Player::new(FS, BodyMix::MALE);
        p.set_glide(0.0);
        p.set_drone(73.42);
        p.set_pressure(pressure);
        p.set_breath(breath);
        let f = pitch(&play(&mut p, 1.5));
        assert!(cents(f, 73.42).abs() < 2.0, "at {pressure} cmH2O and breath {breath} the drone sounds at {f:.2} Hz ({:+.1} ct)", cents(f, 73.42));
    }
}

#[test]
fn the_drone_is_as_bright_as_a_recorded_one() {
    // two recorded drones near 70 Hz carry -14 to -25 dB of their level in 1-2 kHz and -22 to
    // -30 dB in 2-4 kHz (docs/investigation-didgeridoo-timbre.md)
    let (_, out) = drone(73.42, 0.0, 0.5, 1.5);
    let (mid, high) = (band(tail(&out, 0.5), 73.42, 1000.0, 2000.0), band(tail(&out, 0.5), 73.42, 2000.0, 4000.0));
    assert!((-25.0..-12.0).contains(&mid) && (-32.0..-20.0).contains(&high), "1-2 kHz at {mid:.1} dB, 2-4 kHz at {high:.1} dB");
}

#[test]
fn lips_left_to_buzz_still_drone() {
    // the valve the held lips replaced: the bore's pressure drives it, and it locks near the drone
    let mut p = Player::with(FS, BodyMix::MALE, BORE, Embouchure { swing: 0.0, pull: 69.0, ..EMBOUCHURE });
    p.set_glide(0.0);
    p.set_drone(73.42);
    p.set_breath(1.0);
    let out = play(&mut p, 1.5);
    let f = pitch(&out);
    assert!(out.iter().all(|x| x.is_finite()) && rms(tail(&out, 0.3)) > 0.05, "it sounds");
    assert!(cents(f, 73.42).abs() < 30.0, "left to buzz, a 73.42 Hz drone sounds at {f:.2} Hz");
}

#[test]
fn the_mouth_colours_the_drone_but_holds_its_pitch() {
    let (_, oo) = drone(73.42, 0.0, 0.0, 1.5);
    let (_, ee) = drone(73.42, 0.0, 1.0, 1.5);
    let (f_oo, f_ee) = (pitch(&oo), pitch(&ee));
    assert!(cents(f_oo, f_ee).abs() < 10.0, "\"oo\" at {f_oo:.2} Hz, \"ee\" at {f_ee:.2} Hz");
    // the harmonics' levels against the fundamental's: the tongue moves those within 40 dB of it
    let rel = |x: &[f64], f0: f64| {
        let h = harmonics(tail(x, 0.5), f0, 20);
        h.iter().map(|d| d - h[0]).collect::<Vec<f64>>()
    };
    let (h_oo, h_ee) = (rel(&oo, f_oo), rel(&ee, f_ee));
    let moved = (1..20).filter(|&k| h_oo[k] > -40.0 || h_ee[k] > -40.0).map(|k| (h_ee[k] - h_oo[k]).abs()).fold(0.0, f64::max);
    assert!(moved > 6.0, "the tongue moved no audible harmonic more than {moved:.1} dB");
    // and whole bands, as a player's does: "oo" fills 800-1150 Hz, "ee" 1750-2600 Hz
    let low = band(tail(&oo, 0.5), 73.42, 800.0, 1150.0) - band(tail(&ee, 0.5), 73.42, 800.0, 1150.0);
    let high = band(tail(&ee, 0.5), 73.42, 1750.0, 2600.0) - band(tail(&oo, 0.5), 73.42, 1750.0, 2600.0);
    // (the hiss between the lips fills the upper band a little, whatever the tongue does)
    assert!(low > 6.0 && high > 4.0, "\"oo\" has {low:.1} dB more at 800-1150 Hz, \"ee\" {high:.1} dB more at 1750-2600 Hz");
}

#[test]
fn tightened_lips_toot_on_the_second_resonance() {
    let (lo, hi) = Player::new(FS, BodyMix::MALE).range();
    // 110 and 130.81 Hz are where the toot is weakest against the drone
    for hz in [lo * 1.01, 73.42, 110.0, 130.81, hi * 0.99] {
        let (mut p, out) = drone(hz, 1.0, 0.5, 1.5);
        let second = BORE.resonances(p.length(), 2)[1];
        let f = pitch(&out);
        assert!(cents(f, second).abs() < 30.0, "a toot over {hz:.2} Hz sounds at {f:.2} Hz, the second resonance is {second:.2} Hz");
        // an accent over the drone, below the voice's limiter (at 0.75)
        let drone = rms(tail(&drone(hz, 0.0, 0.5, 1.5).1, 0.5));
        let (level, peak) = (rms(tail(&out, 0.5)), tail(&out, 0.5).iter().fold(0.0f64, |m, x| m.max(x.abs())));
        let db = 20.0 * (level / drone).log10();
        assert!(db > 0.0 && db < 7.5 && peak < 0.6, "a toot over {hz:.2} Hz is {db:+.1} dB against the drone, peak {peak:.2}");
    }
}

#[test]
fn held_lips_jump_to_the_toot_past_halfway_and_the_level_with_them() {
    let (_, relaxed) = drone(73.42, 0.0, 0.5, 1.5);
    let (_, nearly) = drone(73.42, 0.4, 0.5, 1.5);
    let (_, over) = drone(73.42, 0.6, 0.5, 1.5);
    let (_, tight) = drone(73.42, 1.0, 0.5, 1.5);
    let level = |x: &[f64]| 20.0 * rms(tail(x, 0.5)).log10();
    assert!(cents(pitch(&nearly), 73.42).abs() < 2.0 && (level(&nearly) - level(&relaxed)).abs() < 0.1, "lips tightened to 0.4 still drone, at the drone's level");
    assert!(cents(pitch(&over), pitch(&tight)).abs() < 2.0 && (level(&over) - level(&tight)).abs() < 0.1, "lips tightened to 0.6 toot, at the toot's level");
}

#[test]
fn the_throat_held_narrow_fills_out_the_low_mids() {
    // the engine's own opening for a breath soaks up 300-500 Hz behind the mouth; held narrow, the
    // throat leaves it in the drone. Opened and narrowed again, the drone is as it was.
    let oo = |throats: &[f64]| {
        let mut p = Player::new(FS, BodyMix::MALE);
        for &cm2 in throats {
            p.set_throat(cm2);
        }
        p.set_glide(0.0);
        p.set_drone(73.42);
        p.set_mouth(0.0);
        p.set_breath(1.0);
        band(tail(&play(&mut p, 1.5), 0.5), 73.42, 300.0, 500.0)
    };
    let (narrow, wide, back) = (oo(&[]), oo(&[-1.0]), oo(&[-1.0, THROAT]));
    assert!(narrow - wide > 2.0, "300-500 Hz: {narrow:.1} dB with the throat narrow, {wide:.1} dB with it wide");
    assert!((narrow - back).abs() < 0.1, "narrowed again it is as it was: {narrow:.1} dB, {back:.1} dB");
}

#[test]
fn the_tongue_opening_the_mouth_leaves_the_lips_their_air() {
    // a tongue that drops from "oo" to "ah" makes room in the mouth, and the air to fill it comes
    // through the throat: held too narrow, the lips go without and the drone drops out
    let dip = |throat: f64| {
        let mut p = Player::new(FS, BodyMix::MALE);
        p.set_throat(throat);
        p.set_drone(91.7);
        p.set_breath(0.9);
        let mut mouth = 0.05;
        let mut out = vec![0.0f32; 2 * FS as usize];
        for (ms, block) in out.chunks_mut(48).enumerate() {
            // as quickly as a rhythm moves it
            mouth += ((if ms >= 1000 { 0.55 } else { 0.05 }) - mouth) * (1.0 - (-0.001f64 / 0.035).exp());
            p.set_mouth(mouth);
            p.render(block);
        }
        let level = |t: f64| 20.0 * rms(&out[(t * FS) as usize..(t * FS) as usize + 1056].iter().map(|v| *v as f64).collect::<Vec<_>>()).log10();
        (0..20).map(|k| level(1.0 + 0.02 * k as f64)).fold(f64::MAX, f64::min) - level(0.9)
    };
    let (held, narrow) = (dip(THROAT), dip(0.045));
    assert!(held > -9.0, "as the tongue opens the mouth the drone dips {held:.1} dB");
    assert!(narrow < held - 3.0, "and with the throat at 0.045 cm² it dips {narrow:.1} dB");
}

#[test]
fn the_breath_hisses_between_the_harmonics() {
    // a recorded drone's harmonics above 2 kHz stand only a few dB over the breath's noise. The
    // lips can hiss (off as the instrument comes: it was heard as a sputter with darker lips);
    // the hiss leaves the pitch and the level where they were.
    let play_with = |hiss: f64| {
        let mut p = Player::with(FS, BodyMix::MALE, BORE, Embouchure { hiss, ..EMBOUCHURE });
        p.set_glide(0.0);
        p.set_drone(73.42);
        p.set_breath(1.0);
        play(&mut p, 2.0)
    };
    // how far the harmonics in 2-4 kHz stand over what lies halfway between them (dB)
    let clear = |x: &[f64]| {
        let f = pitch(x);
        let x = tail(x, 1.0);
        let (on, off) = (harmonics(x, f, 54), harmonics(x, f / 2.0, 109));
        let mean = |v: Vec<f64>| 10.0 * (v.iter().map(|d| pow(10.0, d / 10.0)).sum::<f64>() / v.len() as f64).log10();
        let between: Vec<f64> = off.iter().enumerate().filter(|(k, _)| k % 2 == 0 && (*k as f64 + 1.0) * f / 2.0 >= 2000.0 && (*k as f64 + 1.0) * f / 2.0 < 4000.0).map(|(_, d)| *d).collect();
        let at: Vec<f64> = on.iter().enumerate().filter(|(k, _)| (*k as f64 + 1.0) * f >= 2000.0 && (*k as f64 + 1.0) * f < 4000.0).map(|(_, d)| *d).collect();
        mean(at) - mean(between)
    };
    let (plain, hissing) = (play_with(0.0), play_with(1e-4));
    let (c0, c1) = (clear(&plain), clear(&hissing));
    assert!(c0 > 30.0 && c1 < c0 - 20.0 && c1 > 3.0, "2-4 kHz harmonics stand {c0:.0} dB clear without the hiss, {c1:.0} dB with it");
    let (f0, f1) = (pitch(&plain), pitch(&hissing));
    let level = 20.0 * (rms(tail(&hissing, 1.0)) / rms(tail(&plain, 1.0))).log10();
    assert!(cents(f1, f0).abs() < 2.0 && level.abs() < 1.0, "the hiss moves the pitch {:+.1} ct and the level {level:+.1} dB", cents(f1, f0));
}

#[test]
fn lips_that_move_less_darken_the_toot() {
    // `tight_swing`: lips tightened into the toot can be made to swing less far than relaxed
    // ones, which takes the top off the toot (as the instrument comes they swing as far)
    let share = |tight_swing: f64| {
        let mut p = Player::with(FS, BodyMix::MALE, BORE, Embouchure { tight_swing, ..EMBOUCHURE });
        p.set_glide(0.0);
        p.set_drone(91.7);
        p.set_toot(1.0);
        p.set_mouth(0.3);
        p.set_breath(1.0);
        let out = play(&mut p, 1.5);
        let f = pitch(&out);
        band(tail(&out, 0.5), f, 900.0, 8000.0)
    };
    let (full, less) = (share(1.0), share(0.4));
    assert!(less < full - 2.0, "above 900 Hz: a toot swung as far as the drone {full:.1} dB of its whole, one swung 0.4 as far {less:.1} dB");
}

#[test]
fn a_bore_without_a_second_resonance_still_makes_a_player() {
    // so lossy and flared that its longest has one peak: the valve doesn't need the second, and
    // held lips toot where a plain bore's would be
    let odd = Bore { bell: 20.0, flare: 6.0, loss: 20.0, ..BORE };
    for lips in [EMBOUCHURE, Embouchure { swing: 0.0, ..EMBOUCHURE }] {
        let mut p = Player::with(FS, BodyMix::MALE, odd, lips);
        p.set_breath(1.0);
        p.set_toot(1.0);
        assert!(play(&mut p, 0.5).iter().all(|x| x.is_finite()), "it plays");
    }
}

#[test]
fn the_pitch_wheel_bends_at_once_whatever_the_slide() {
    // a slow slide set between notes, then a whole tone up on the wheel
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_glide(0.0);
    p.set_drone(73.42);
    p.set_breath(1.0);
    play(&mut p, 1.0);
    p.set_glide(2.0);
    p.set_bend(pow(2.0, 2.0 / 12.0));
    let f = pitch(&play(&mut p, 0.5));
    assert!((cents(f, 73.42) - 200.0).abs() < 15.0, "bent a whole tone up, it sounds at {f:.2} Hz ({:+.1} ct)", cents(f, 73.42));
}

#[test]
fn a_drone_stays_finite_through_every_control_and_stops_with_the_breath() {
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_breath(1.0);
    let mut out = play(&mut p, 1.0);
    assert!(rms(tail(&out, 0.3)) > 0.05, "the drone sounds");
    // everything at once: a glide down, the tongue forward, singing into it, harder breath
    p.set_glide(0.1);
    p.set_drone(55.0);
    p.set_mouth(1.0);
    p.set_voice(Some(130.0));
    p.set_pressure(20.0);
    out.extend(play(&mut p, 1.0));
    p.set_toot(1.0);
    out.extend(play(&mut p, 1.0));
    p.set_voice(None);
    p.set_breath(0.0);
    // the breath lets go over about 70 ms, and the bore rings down after it (Q about 45)
    out.extend(play(&mut p, 2.0));
    assert!(out.iter().all(|x| x.is_finite() && x.abs() <= 1.0), "finite and within ±1");
    assert!(rms(tail(&out, 0.2)) < 1e-3, "it stops with the breath: {}", rms(tail(&out, 0.2)));
}
