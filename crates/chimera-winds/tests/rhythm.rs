//! The player's rhythm: the tongue's stops, and the beats made of them.
use chimera::anatomy::human::BodyMix;
use chimera_winds::didgeridoo::{Player, Stop};
use chimera_winds::rhythm::{BARS, Rhythm};

const FS: f64 = 48000.0;
/// The rhythm and the stops move every millisecond.
const STEP: usize = 48;

/// The level (dB) of each 30 ms of `x`, every 5 ms.
fn levels(x: &[f32]) -> Vec<f64> {
    let (win, hop) = (1440, 240);
    (0..(x.len() - win) / hop).map(|i| 10.0 * (x[i * hop..i * hop + win].iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / win as f64 + 1e-12).log10()).collect()
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

/// The standard deviation of the levels (dB), and the 99th percentile of their rise over 50 ms (dB).
fn movement(l: &[f64]) -> (f64, f64) {
    let m = mean(l);
    let sd = (l.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / l.len() as f64).sqrt();
    let mut rise: Vec<f64> = l.windows(11).map(|w| w[10] - w[0]).collect();
    rise.sort_by(|a, b| a.partial_cmp(b).unwrap());
    (sd, rise[rise.len() * 99 / 100])
}

fn rhythm(seconds: f64, restart_at: Option<f64>) -> Vec<f32> {
    let mut p = Player::new(FS, BodyMix::MALE);
    let mut r = Rhythm::new(&BARS, 104.0);
    let mut out = vec![0.0f32; (seconds * FS) as usize];
    for (i, block) in out.chunks_mut(STEP).enumerate() {
        if restart_at.is_some_and(|t| i == (t * FS) as usize / STEP) {
            r.restart();
        }
        r.play(&mut p, 1.0, STEP as f64 / FS);
        p.render(block);
    }
    out
}

#[test]
fn the_tongue_stops_the_air_and_lets_it_go() {
    for place in [Stop::Tip, Stop::Back] {
        let mut p = Player::new(FS, BodyMix::MALE);
        p.set_mouth(0.3);
        p.set_breath(1.0);
        let mut out = vec![0.0f32; 2 * FS as usize];
        for (i, block) in out.chunks_mut(STEP).enumerate() {
            let t = (i * STEP) as f64 / FS;
            p.set_stop(place, if (1.0..1.07).contains(&t) { 1.0 } else { 0.0 });
            p.render(block);
        }
        assert!(out.iter().all(|v| v.is_finite()));
        let l = levels(&out);
        let at = |t: f64| (t * 200.0) as usize;
        let steady = mean(&l[at(0.7)..at(0.95)]);
        let moved = &l[at(1.0)..at(1.4)];
        let (low, high) = (moved.iter().cloned().fold(f64::MAX, f64::min) - steady, moved.iter().cloned().fold(f64::MIN, f64::max) - steady);
        let after = mean(&l[at(1.7)..at(1.95)]) - steady;
        // the tip shuts the mouth off just behind the lips, and the drone dips; behind the back of
        // the tongue the mouth still holds air for them, so the drone barely dips before the burst
        let dips = if place == Stop::Tip { -3.0 } else { -0.5 };
        assert!(low < dips && high > 2.0, "{place:?}: the drone dips {low:.1} dB and comes back {high:+.1} dB over where it was");
        assert!(after.abs() < 1.0, "{place:?}: let go, the drone is as it was ({after:+.1} dB)");
    }
}

#[test]
fn a_rhythm_moves_the_drone() {
    // the pushes and the stops move the level by a couple of dB (standard deviation) and bring
    // it up several dB within a twentieth of a second; a drone held still moves by nothing
    let played = rhythm(15.0, None);
    assert!(played.iter().all(|v| v.is_finite()));
    let (sd, rise) = movement(&levels(&played[FS as usize / 2..]));
    assert!(sd > 1.5 && sd < 9.0 && rise > 4.0, "the rhythm's level moves {sd:.1} dB and comes up {rise:.1} dB in 50 ms");
    let mut p = Player::new(FS, BodyMix::MALE);
    p.set_breath(1.0);
    let mut held = vec![0.0f32; 3 * FS as usize];
    p.render(&mut held);
    let (sd, rise) = movement(&levels(&held[FS as usize..]));
    assert!(sd < 0.5 && rise < 1.0, "a held drone's level moves {sd:.2} dB and comes up {rise:.2} dB in 50 ms");
}

#[test]
fn no_beat_of_the_rhythm_loses_the_drone() {
    // every sixteenth of the eight bars sounds: none falls more than 9 dB under the middle one
    // (the tongue opening the mouth once took 15 dB off the beat after it)
    let played = rhythm(19.0, None);
    let six = 15.0 / 104.0;
    let mut level: Vec<f64> = (0..128)
        .map(|i| {
            let x = &played[(i as f64 * six * FS) as usize..((i + 1) as f64 * six * FS) as usize];
            10.0 * (x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len() as f64 + 1e-12).log10()
        })
        .collect();
    let quietest = level.iter().cloned().fold(f64::MAX, f64::min);
    level.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let (middle, loudest) = (level[64], level[127]);
    assert!(quietest > middle - 9.0, "the quietest sixteenth is {:.1} dB under the middle one", middle - quietest);
    // and the pushed beats stand over it
    assert!(loudest > middle + 1.5, "the loudest sixteenth is {:.1} dB over the middle one", loudest - middle);
}

#[test]
fn a_rhythm_plays_the_same_every_time_and_from_the_top() {
    let (a, b) = (rhythm(3.0, None), rhythm(3.0, None));
    assert!(a == b, "two players play it alike");
    // restarted, its beats land as they did from the start (the air is still moving from before,
    // so the sound is not sample for sample the same: the levels are)
    let c = rhythm(7.0, Some(4.0));
    let (first, again) = (levels(&a[FS as usize..3 * FS as usize]), levels(&c[5 * FS as usize..7 * FS as usize]));
    let apart = first.iter().zip(&again).map(|(x, y)| (x - y).abs()).sum::<f64>() / first.len() as f64;
    assert!(apart < 1.5, "restarted, its levels are {apart:.2} dB from the first time's on average");
}
