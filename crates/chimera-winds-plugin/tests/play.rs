//! The plugin's instrument as a keyboard player meets it: keys cut the bore in tune, a held key
//! slides to the next, the mod wheel toots, the pedal and the breath controller hold and stop the
//! breath, the pitch wheel bends, and it falls silent and sleeps after the last note.
use chimera::analysis::pitch::{YinOpts, yin_pitch};
use chimera_winds_plugin::core::{Core, Event, Settings};

const FS: f64 = 48000.0;

fn core() -> Core {
    Core::new(FS, &Settings::still())
}

/// `seconds` of output, rendered in host-sized blocks.
fn play(c: &mut Core, seconds: f64) -> Vec<f64> {
    let mut out = vec![0.0f32; (seconds * FS) as usize];
    for block in out.chunks_mut(256) {
        c.render(block);
    }
    out.iter().map(|&x| x as f64).collect()
}

fn tail(x: &[f64], seconds: f64) -> &[f64] {
    &x[x.len() - (seconds * FS) as usize..]
}

fn pitch(x: &[f64]) -> f64 {
    let p = yin_pitch(tail(x, 0.2), FS, YinOpts { min_f0: Some(25.0), max_f0: Some(1000.0), threshold: Some(0.2) });
    if p.aperiodicity > 0.3 { 0.0 } else { p.f0 }
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

fn hz(note: u8) -> f64 {
    440.0 * 2f64.powf((note as f64 - 69.0) / 12.0)
}

fn on(c: &mut Core, note: u8) {
    c.event(Event::NoteOn { note, velocity: 1.0 });
}

fn assert_near(f: f64, hz: f64, tolerance: f64, what: &str) {
    assert!(f > 0.0 && cents(f, hz).abs() < tolerance, "{what}: sounds at {f:.2} Hz, wanted {hz:.2} ({:+.1} ct)", cents(f, hz));
}

#[test]
fn keys_play_their_notes_and_fold_into_the_bores_range() {
    // D2, A2 and E3 lie in the bore's range; C4 plays an octave down, as C3
    for (note, want) in [(38, hz(38)), (45, hz(45)), (52, hz(52)), (60, hz(48))] {
        let mut c = core();
        on(&mut c, note);
        let out = play(&mut c, 1.5);
        assert_near(pitch(&out), want, 12.0, &format!("note {note}"));
    }
}

/// How far the level of each 30 ms moves (dB, standard deviation), every 5 ms.
fn level_movement(x: &[f64]) -> f64 {
    let l: Vec<f64> = (0..(x.len() - 1440) / 240).map(|i| 10.0 * (x[i * 240..i * 240 + 1440].iter().map(|v| v * v).sum::<f64>() / 1440.0 + 1e-12).log10()).collect();
    let mean = l.iter().sum::<f64>() / l.len() as f64;
    (l.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / l.len() as f64).sqrt()
}

#[test]
fn the_rhythm_plays_a_held_key_in_beats_and_hands_the_tongue_back() {
    let mut c = Core::new(FS, &Settings::default());
    c.event(Event::NoteOn { note: 38, velocity: 0.8 });
    let beats = play(&mut c, 5.0);
    assert!(beats.iter().all(|x| x.is_finite()));
    let moving = level_movement(&beats[24000..]);
    assert!(moving > 1.5, "a held key's level moves {moving:.1} dB");
    // a faster tempo brings the first accent of the second bar sooner: the rhythm follows it
    let bar = |tempo: f32| {
        let mut c = Core::new(FS, &Settings { tempo, ..Settings::default() });
        c.event(Event::NoteOn { note: 38, velocity: 0.8 });
        play(&mut c, 3.0)
    };
    assert!(bar(134.0) != bar(100.0), "the tempo changes what is played");
    // turned off mid-note, the drone is held still again where the Mouth parameter has the tongue
    c.apply(&Settings::still());
    let still = play(&mut c, 2.0);
    let held = level_movement(&still[48000..]);
    assert!(held < 0.5, "with the rhythm off its level moves {held:.2} dB");
    let mut plain = core();
    plain.event(Event::NoteOn { note: 38, velocity: 0.8 });
    let reference = play(&mut plain, 2.0);
    let (a, b) = (rms(&still[72000..]), rms(&reference[72000..]));
    assert!((20.0 * (a / b).log10()).abs() < 0.5, "and as loud as a drone that was never in a rhythm: {a:.4} against {b:.4}");
    // a key let go in the middle of a beat stops as any drone does
    let mut c = Core::new(FS, &Settings::default());
    c.event(Event::NoteOn { note: 38, velocity: 0.8 });
    play(&mut c, 1.37);
    c.event(Event::NoteOff { note: 38 });
    let after = play(&mut c, 3.0);
    assert!(c.asleep() && after[after.len() - 4800..].iter().all(|x| *x == 0.0), "silent and asleep after the key is up");
}

#[test]
fn keys_at_the_ends_of_the_range_play_in_tune() {
    // A1 and F♯3 are the bore's lowest and highest keys; G3 is past its top and plays as G2
    for (note, want) in [(33, hz(33)), (54, hz(54)), (55, hz(43))] {
        let mut c = core();
        on(&mut c, note);
        let out = play(&mut c, 1.5);
        assert_near(pitch(&out), want, 5.0, &format!("note {note}"));
    }
}

#[test]
fn a_held_key_slides_to_the_next_and_back() {
    let mut c = core();
    on(&mut c, 38);
    play(&mut c, 1.0);
    on(&mut c, 45);
    assert_near(pitch(&play(&mut c, 1.0)), hz(45), 12.0, "sliding up to A2 with D2 held");
    c.event(Event::NoteOff { note: 45 });
    assert_near(pitch(&play(&mut c, 1.0)), hz(38), 12.0, "back to D2 when A2 lets go");
    c.event(Event::NoteOff { note: 38 });
    let out = play(&mut c, 3.0);
    assert!(rms(tail(&out, 0.3)) < 1e-4, "the last key up stops the breath: {}", rms(tail(&out, 0.3)));
    assert!(c.asleep(), "silent, it sleeps");
}

#[test]
fn the_mod_wheel_toots_past_halfway() {
    let mut c = core();
    on(&mut c, 38);
    let drone = pitch(&play(&mut c, 1.0));
    c.event(Event::Control { cc: 1, value: 0.7 });
    let toot = pitch(&play(&mut c, 1.0));
    // the second resonance is about 2.35 times the first
    assert!(toot / drone > 2.2 && toot / drone < 2.5, "the toot at {toot:.2} Hz over a {drone:.2} Hz drone");
    // between the two thresholds it holds whichever it was
    c.event(Event::Control { cc: 1, value: 0.5 });
    assert!(pitch(&play(&mut c, 0.5)) / drone > 2.2, "at half the toot holds");
    c.event(Event::Control { cc: 1, value: 0.0 });
    assert_near(pitch(&play(&mut c, 1.0)), drone, 10.0, "the wheel down, the drone again");
}

#[test]
fn the_pedal_holds_the_breath_after_the_keys() {
    let mut c = core();
    c.event(Event::Control { cc: 64, value: 1.0 });
    on(&mut c, 40);
    play(&mut c, 0.5);
    c.event(Event::NoteOff { note: 40 });
    let held = play(&mut c, 1.0);
    assert_near(pitch(&held), hz(40), 12.0, "held by the pedal");
    c.event(Event::Control { cc: 64, value: 0.0 });
    let out = play(&mut c, 2.5);
    assert!(rms(tail(&out, 0.3)) < 1e-4, "the pedal up stops it");
}

#[test]
fn velocity_and_the_breath_controller_set_the_breath() {
    let level = |velocity: f32, breath_cc: Option<f32>| {
        let mut c = core();
        if let Some(v) = breath_cc {
            c.event(Event::Control { cc: 2, value: v });
        }
        c.event(Event::NoteOn { note: 38, velocity });
        rms(tail(&play(&mut c, 1.5), 0.5))
    };
    let (soft, hard) = (level(0.0, None), level(1.0, None));
    assert!(soft > 0.02, "the softest note still speaks: rms {soft}");
    let db = 20.0 * (hard / soft).log10();
    assert!(db > 4.0, "the hardest is {db:.1} dB above the softest");
    assert!(level(1.0, Some(0.0)) < 1e-3, "no breath from the breath controller, no drone");
}

#[test]
fn the_pitch_wheel_bends_by_its_range() {
    let mut c = core();
    on(&mut c, 38);
    play(&mut c, 1.0);
    c.event(Event::Bend(1.0));
    assert_near(pitch(&play(&mut c, 0.5)), hz(40), 15.0, "D2 bent up the default two semitones");
    c.apply(&Settings { bend_range: 5.0, ..Settings::still() });
    assert_near(pitch(&play(&mut c, 0.5)), hz(43), 15.0, "and with a range of five");
    c.event(Event::Bend(0.5));
    assert_near(pitch(&play(&mut c, 0.5)), hz(38), 15.0, "the wheel back at rest");
}

#[test]
fn the_toot_parameter_and_the_mod_wheel_take_turns() {
    // whichever moved last holds
    let mut c = core();
    on(&mut c, 38);
    play(&mut c, 0.5);
    c.event(Event::Control { cc: 1, value: 1.0 });
    let drone = hz(38);
    assert!(pitch(&play(&mut c, 1.0)) / drone > 2.2, "the wheel toots");
    c.apply(&Settings { toot: true, ..Settings::still() });
    c.apply(&Settings { toot: false, ..Settings::still() });
    assert_near(pitch(&play(&mut c, 1.0)), drone, 12.0, "the parameter moved last: no toot");
}

#[test]
fn all_notes_off_and_a_reset_stop_it() {
    for stop in [Some(Event::Control { cc: 123, value: 0.0 }), Some(Event::AllOff), None] {
        let mut c = core();
        on(&mut c, 38);
        on(&mut c, 45);
        play(&mut c, 0.5);
        match stop {
            Some(e) => c.event(e),
            None => c.reset(),
        }
        let out = play(&mut c, 2.5);
        assert!(rms(tail(&out, 0.3)) < 1e-4, "{stop:?} stops it: {}", rms(tail(&out, 0.3)));
    }
}

#[test]
fn it_sleeps_until_the_next_note_and_wakes_in_tune() {
    let mut c = core();
    play(&mut c, 0.5);
    assert!(c.asleep(), "with no note it sleeps");
    on(&mut c, 45);
    assert!(!c.asleep());
    assert_near(pitch(&play(&mut c, 1.5)), hz(45), 12.0, "woken by a note");
}

#[test]
fn a_hosts_flood_of_controller_parameters_leaves_it_playing() {
    // SoundCraft's VST3 host sends every parameter when it starts the plugin, the wrapper's MIDI
    // controllers among them, all at zero: seven channels' worth, then part of an eighth
    let mut clean = core();
    on(&mut clean, 38);
    let want = play(&mut clean, 1.5);

    let mut c = core();
    c.apply(&Settings::still());
    for channel in 0..8 {
        for cc in 0..if channel < 7 { 128 } else { 101 } {
            c.event(Event::Control { cc, value: 0.0 });
        }
        if channel < 7 {
            c.event(Event::Pressure(0.0));
            c.event(Event::Bend(0.0));
        }
    }
    play(&mut c, 0.2);
    c.apply(&Settings::still());
    on(&mut c, 38);
    let out = play(&mut c, 1.5);
    assert_near(pitch(&out), hz(38), 12.0, "D2 after the flood");
    let (a, b) = (rms(tail(&out, 0.2)), rms(tail(&want, 0.2)));
    assert!((a / b - 1.0).abs() < 0.02, "as loud as without the flood: rms {a:.4} against {b:.4}");

    // the next block's controllers play as ever
    c.apply(&Settings::still());
    c.event(Event::Bend(0.0));
    let out = play(&mut c, 1.0);
    assert_near(pitch(&out), hz(36), 12.0, "the wheel fully down after the flood");
}
