//! The plugin as a CLAP host meets it, through `clap_entry`, which is how a DAW loads the bundle.
//! The factory lists it, along with its parameters. Activated, a note sounds its drone in tune on
//! both channels, the mod wheel and the Toot parameter toot, and the last key up lets it fall
//! silent. Below its lowest sample rate it stays silent, and it can be activated again at another
//! rate.
use chimera::analysis::pitch::{YinOpts, yin_pitch};
use chimera_winds_plugin::clap_entry;
use clap_sys::audio_buffer::clap_audio_buffer;
use clap_sys::events::{
    CLAP_CORE_EVENT_SPACE_ID, CLAP_EVENT_MIDI, CLAP_EVENT_NOTE_OFF, CLAP_EVENT_NOTE_ON, CLAP_EVENT_PARAM_VALUE, clap_event_header, clap_event_midi, clap_event_note, clap_event_param_value,
    clap_input_events, clap_output_events,
};
use clap_sys::ext::params::{CLAP_EXT_PARAMS, clap_param_info, clap_plugin_params};
use clap_sys::factory::plugin_factory::{CLAP_PLUGIN_FACTORY_ID, clap_plugin_factory};
use clap_sys::host::clap_host;
use clap_sys::plugin::clap_plugin;
use clap_sys::process::{CLAP_PROCESS_ERROR, clap_process};
use clap_sys::version::CLAP_VERSION;
use std::ffi::{CStr, c_char, c_void};
use std::mem::size_of;
use std::ptr::{null, null_mut};

const BLOCK: usize = 512;

unsafe extern "C" fn no_extension(_: *const clap_host, _: *const c_char) -> *const c_void {
    null()
}

unsafe extern "C" fn ignore(_: *const clap_host) {}

/// One event, as the host lays it out.
enum Ev {
    Note(clap_event_note),
    Midi(clap_event_midi),
    Param(clap_event_param_value),
}

fn header(type_: u16, size: usize, time: u32) -> clap_event_header {
    clap_event_header { size: size as u32, time, space_id: CLAP_CORE_EVENT_SPACE_ID, type_, flags: 0 }
}

fn note(on: bool, key: i16, time: u32) -> Ev {
    let type_ = if on { CLAP_EVENT_NOTE_ON } else { CLAP_EVENT_NOTE_OFF };
    Ev::Note(clap_event_note { header: header(type_, size_of::<clap_event_note>(), time), note_id: -1, port_index: 0, channel: 0, key, velocity: 1.0 })
}

fn midi(data: [u8; 3], time: u32) -> Ev {
    Ev::Midi(clap_event_midi { header: header(CLAP_EVENT_MIDI, size_of::<clap_event_midi>(), time), port_index: 0, data })
}

fn param(id: u32, value: f64) -> Ev {
    Ev::Param(clap_event_param_value { header: header(CLAP_EVENT_PARAM_VALUE, size_of::<clap_event_param_value>(), 0), param_id: id, cookie: null_mut(), note_id: -1, port_index: -1, channel: -1, key: -1, value })
}

unsafe extern "C" fn events_size(list: *const clap_input_events) -> u32 {
    unsafe { (*((*list).ctx as *const Vec<Ev>)).len() as u32 }
}

unsafe extern "C" fn events_get(list: *const clap_input_events, i: u32) -> *const clap_event_header {
    let events = unsafe { &*((*list).ctx as *const Vec<Ev>) };
    match &events[i as usize] {
        Ev::Note(e) => &e.header,
        Ev::Midi(e) => &e.header,
        Ev::Param(e) => &e.header,
    }
}

unsafe extern "C" fn drop_output(_: *const clap_output_events, _: *const clap_event_header) -> bool {
    true
}

/// A plugin instance from the factory, as a host holds it.
struct Instance {
    plugin: *const clap_plugin,
    _host: Box<clap_host>,
    active: bool,
}

impl Instance {
    fn new() -> Self {
        unsafe {
            #[cfg(target_os = "macos")]
            let entry = if let Some(path) = std::env::var_os("WINDS_CLAP_BINARY") {
                // Keep the library loaded for this host process.
                unsafe extern "C" {
                    fn dlopen(path: *const c_char, flags: i32) -> *mut c_void;
                    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
                }
                let path = std::ffi::CString::new(path.as_encoded_bytes()).unwrap();
                let handle = dlopen(path.as_ptr(), 2 | 4);
                assert!(!handle.is_null(), "failed to load {path:?}");
                let symbol = dlsym(handle, c"clap_entry".as_ptr());
                assert!(!symbol.is_null());
                &*symbol.cast::<clap_sys::entry::clap_plugin_entry>()
            } else {
                &clap_entry
            };
            #[cfg(not(target_os = "macos"))]
            let entry = &clap_entry;
            assert!(entry.init.unwrap()(c"".as_ptr()));
            let factory = entry.get_factory.unwrap()(CLAP_PLUGIN_FACTORY_ID.as_ptr()) as *const clap_plugin_factory;
            assert!(!factory.is_null(), "no plugin factory");
            assert_eq!((*factory).get_plugin_count.unwrap()(factory), 1);
            let desc = (*factory).get_plugin_descriptor.unwrap()(factory, 0);
            let (id, name) = if cfg!(feature = "harmonica-v1") {
                (c"com.github.gothicpixie.chimera-winds.harmonica-v1", c"Chimera Winds Harmonica 1")
            } else if cfg!(feature = "harmonica") {
                (c"com.github.gothicpixie.chimera-winds.harmonica-lab", c"Chimera Winds Harmonica Lab")
            } else {
                (c"com.github.gothicpixie.chimera-winds.didgeridoo", c"Chimera Winds Didgeridoo")
            };
            assert_eq!(CStr::from_ptr((*desc).id), id);
            assert_eq!(CStr::from_ptr((*desc).name), name);
            let host = Box::new(clap_host {
                clap_version: CLAP_VERSION,
                host_data: null_mut(),
                name: c"chimera-winds test host".as_ptr(),
                vendor: c"".as_ptr(),
                url: c"".as_ptr(),
                version: c"0".as_ptr(),
                get_extension: Some(no_extension),
                request_restart: Some(ignore),
                request_process: Some(ignore),
                request_callback: Some(ignore),
            });
            let plugin = (*factory).create_plugin.unwrap()(factory, &*host, (*desc).id);
            assert!(!plugin.is_null(), "the factory made no plugin");
            assert!((*plugin).init.unwrap()(plugin));
            Instance { plugin, _host: host, active: false }
        }
    }

    /// The parameters: id, name, and default value.
    fn params(&self) -> Vec<(u32, String, f64)> {
        unsafe {
            let ext = (*self.plugin).get_extension.unwrap()(self.plugin, CLAP_EXT_PARAMS.as_ptr()) as *const clap_plugin_params;
            assert!(!ext.is_null(), "no params extension");
            (0..(*ext).count.unwrap()(self.plugin))
                .map(|i| {
                    let mut info: clap_param_info = std::mem::zeroed();
                    assert!((*ext).get_info.unwrap()(self.plugin, i, &mut info));
                    (info.id, CStr::from_ptr(info.name.as_ptr()).to_string_lossy().into_owned(), info.default_value)
                })
                .collect()
        }
    }

    fn param_id(&self, name: &str) -> u32 {
        self.params().into_iter().find(|p| p.1 == name).unwrap_or_else(|| panic!("no parameter {name}")).0
    }

    fn activate(&mut self, fs: f64) {
        self.deactivate();
        unsafe {
            assert!((*self.plugin).activate.unwrap()(self.plugin, fs, 1, BLOCK as u32), "activate at {fs} Hz");
            assert!((*self.plugin).start_processing.unwrap()(self.plugin));
        }
        self.active = true;
    }

    fn deactivate(&mut self) {
        if self.active {
            unsafe {
                (*self.plugin).stop_processing.unwrap()(self.plugin);
                (*self.plugin).deactivate.unwrap()(self.plugin);
            }
            self.active = false;
        }
    }

    /// Process `seconds` in blocks, the events in the first; returns both channels.
    fn play(&self, fs: f64, seconds: f64, events: Vec<Ev>) -> [Vec<f32>; 2] {
        let n = (seconds * fs) as usize;
        let mut out = [vec![0.0f32; n], vec![0.0f32; n]];
        let mut events = Some(events);
        let none: Vec<Ev> = Vec::new();
        for start in (0..n).step_by(BLOCK) {
            let frames = BLOCK.min(n - start);
            let list = events.take();
            let list_ref = list.as_ref().unwrap_or(&none);
            let mut channels = [out[0][start..].as_mut_ptr(), out[1][start..].as_mut_ptr()];
            let mut buffer = clap_audio_buffer { data32: channels.as_mut_ptr(), data64: null_mut(), channel_count: 2, latency: 0, constant_mask: 0 };
            let in_events = clap_input_events { ctx: list_ref as *const Vec<Ev> as *mut c_void, size: Some(events_size), get: Some(events_get) };
            let out_events = clap_output_events { ctx: null_mut(), try_push: Some(drop_output) };
            let process = clap_process {
                steady_time: start as i64,
                frames_count: frames as u32,
                transport: null(),
                audio_inputs: null(),
                audio_outputs: &mut buffer,
                audio_inputs_count: 0,
                audio_outputs_count: 1,
                in_events: &in_events,
                out_events: &out_events,
            };
            let status = unsafe { (*self.plugin).process.unwrap()(self.plugin, &process) };
            assert_ne!(status, CLAP_PROCESS_ERROR, "process failed");
        }
        out
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        self.deactivate();
        unsafe { (*self.plugin).destroy.unwrap()(self.plugin) };
    }
}

fn pitch(x: &[f32], fs: f64) -> f64 {
    let tail: Vec<f64> = x[x.len() - (0.2 * fs) as usize..].iter().map(|&v| v as f64).collect();
    let p = yin_pitch(&tail, fs, YinOpts { min_f0: Some(25.0), max_f0: Some(1000.0), threshold: Some(0.2) });
    if p.aperiodicity > 0.3 { 0.0 } else { p.f0 }
}

fn cents(a: f64, b: f64) -> f64 {
    1200.0 * (a / b).log2()
}

fn rms(x: &[f32]) -> f64 {
    (x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / x.len() as f64).sqrt()
}

#[cfg(not(feature = "harmonica"))]
const D2: f64 = 73.416;

#[cfg(not(feature = "harmonica"))]
#[test]
fn the_factory_lists_the_plugin_and_its_parameters() {
    let plugin = Instance::new();
    let names: Vec<String> = plugin.params().into_iter().map(|p| p.1).collect();
    for name in ["Gain", "Breath", "Mouth", "Toot", "Glide", "Bend Range", "Rhythm", "Tempo", "Sync"] {
        assert!(names.iter().any(|n| n == name), "no {name} among {names:?}");
    }
}

#[cfg(not(feature = "harmonica"))]
#[test]
fn a_host_plays_it() {
    let fs = 48000.0;
    let mut plugin = Instance::new();
    plugin.activate(fs);
    let toot = plugin.param_id("Toot");

    // the rhythm off: a drone held still, to hear what the keys and the wheel do to it
    let [left, right] = plugin.play(fs, 1.5, vec![param(plugin.param_id("Rhythm"), 0.0), note(true, 38, 100)]);
    assert!(left.iter().zip(&right).all(|(l, r)| l == r), "the same on both channels");
    assert!(left[..100].iter().all(|&x| x == 0.0), "silent before the note");
    let drone = pitch(&left, fs);
    assert!(cents(drone, D2).abs() < 12.0, "D2 sounds at {drone:.2} Hz");

    // the mod wheel, as MIDI, up past halfway, then down
    let [wheel, _] = plugin.play(fs, 1.0, vec![midi([0xB0, 1, 100], 0)]);
    let f = pitch(&wheel, fs);
    assert!(f / drone > 2.2 && f / drone < 2.5, "the mod wheel's toot at {f:.2} Hz");
    let [down, _] = plugin.play(fs, 1.0, vec![midi([0xB0, 1, 0], 0)]);
    assert!(cents(pitch(&down, fs), drone).abs() < 10.0, "the wheel down, the drone again");

    // the host's Toot parameter
    let [param_on, _] = plugin.play(fs, 1.0, vec![param(toot, 1.0)]);
    let f = pitch(&param_on, fs);
    assert!(f / drone > 2.2 && f / drone < 2.5, "the Toot parameter's toot at {f:.2} Hz");
    plugin.play(fs, 0.1, vec![param(toot, 0.0)]);

    // the last key up: the drone stops and the output goes to silence
    let [after, _] = plugin.play(fs, 3.0, vec![note(false, 38, 0)]);
    assert!(rms(&after[after.len() - 4800..]) == 0.0, "silent after the last key: {}", rms(&after[after.len() - 4800..]));
}

/// How far the level of each 30 ms moves (dB, standard deviation), every 5 ms.
#[cfg(not(feature = "harmonica"))]
fn level_movement(x: &[f32]) -> f64 {
    let l: Vec<f64> = (0..(x.len() - 1440) / 240).map(|i| 20.0 * (rms(&x[i * 240..i * 240 + 1440]) + 1e-6).log10()).collect();
    let mean = l.iter().sum::<f64>() / l.len() as f64;
    (l.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / l.len() as f64).sqrt()
}

#[cfg(not(feature = "harmonica"))]
#[test]
fn a_held_key_is_played_in_beats_until_the_rhythm_is_turned_off() {
    let fs = 48000.0;
    let mut plugin = Instance::new();
    plugin.activate(fs);
    // as the plugin loads: one key held is a rhythm, its level moving as a player's does
    let [beats, _] = plugin.play(fs, 5.0, vec![note(true, 38, 100)]);
    let moving = level_movement(&beats[24000..]);
    assert!(moving > 1.5, "a held key's level moves {moving:.1} dB");
    // the Rhythm parameter off: the same key held still
    let [still, _] = plugin.play(fs, 2.0, vec![param(plugin.param_id("Rhythm"), 0.0)]);
    let held = level_movement(&still[48000..]);
    assert!(held < 0.5, "with the rhythm off its level moves {held:.2} dB");
    assert!(cents(pitch(&still, fs), D2).abs() < 12.0, "and it is the drone, at {:.2} Hz", pitch(&still, fs));
}

#[cfg(not(feature = "harmonica"))]
#[test]
fn it_is_silent_below_its_lowest_rate_and_plays_after_reactivating() {
    let mut plugin = Instance::new();
    plugin.activate(8000.0);
    let [low, _] = plugin.play(8000.0, 0.5, vec![note(true, 38, 0)]);
    assert!(low.iter().all(|&x| x == 0.0), "silent at 8 kHz");
    plugin.activate(96000.0);
    let [high, _] = plugin.play(96000.0, 1.5, vec![param(plugin.param_id("Rhythm"), 0.0), note(true, 45, 0)]);
    let f = pitch(&high, 96000.0);
    assert!(cents(f, 110.0).abs() < 12.0, "A2 at 96 kHz sounds at {f:.2} Hz");
}

#[cfg(feature = "harmonica")]
#[test]
fn host_plays_reeds_bends_and_sustains() {
    let mut host = Instance::new();
    for name in ["Connected", "Reed Response", "Gain", "Breath", "Mouth", "Cup", "Spread", "Bend Range"] {
        host.param_id(name);
    }
    for mode in [2., 1., 0.] {
        for fs in [44100., 48000., 96000.] {
            host.activate(fs);
            let [left, right] = host.play(fs, 0.55, vec![param(host.param_id("Reed Response"), mode), note(true, 72, 131)]);
            assert_eq!(left, right);
            assert_eq!(rms(&left[..131]), 0.);
            let check = |audio: &[f32], expected: f64| {
                let hz = pitch(audio, fs);
                assert!(cents(hz, expected).abs() < 16., "mode {mode}, {fs}: heard {hz} expected {expected}, level {}", rms(audio));
            };
            check(&left, 523.25);
            // An unavailable note must leave the previous note playing.
            check(&host.play(fs, 0.5, vec![note(true, 30, 0)])[0], 523.25);
            check(&host.play(fs, 0.5, vec![note(true, 71, 0)])[0], 493.88);
            check(&host.play(fs, 0.5, vec![midi([0xe0, 0, 0], 0)])[0], 440.);
            check(&host.play(fs, 0.5, vec![note(false, 71, 0)])[0], 523.25);
            check(&host.play(fs, 0.5, vec![midi([0xb0, 64, 127], 0), note(false, 72, 1)])[0], 523.25);
            let chord = host.play(fs, 0.5, vec![param(host.param_id("Spread"), 1.)]);
            assert!(rms(&chord[0]) > 0.005);
            let tail = host.play(fs, 1.2, vec![midi([0xb0, 64, 0], 0)]);
            assert_eq!(rms(&tail[0][fs as usize..]), 0.);
            host.play(fs, 0.1, vec![param(host.param_id("Spread"), 0.)]);
        }
    }
}

#[cfg(feature = "harmonica")]
#[test]
fn compatible_reeds_share_air_and_released_inner_keys_drop_out() {
    let mut host = Instance::new();
    let fs = 48000.;
    host.activate(fs);
    let level = |x: &[f32], hz: f64| {
        let tail = &x[x.len()-9600..];
        let mut re = 0.;
        let mut im = 0.;
        for (i, &v) in tail.iter().enumerate() {
            let t = std::f64::consts::TAU * i as f64 / tail.len() as f64;
            let (s, c) = (t * hz * 0.2).sin_cos();
            let amp = (1. - t.cos()) * f64::from(v);
            re += amp*c;
            im += amp*s;
        }
        re.hypot(im) / tail.len() as f64
    };
    let [chord,_] = host.play(fs,0.5,vec![note(true,60,0),note(true,64,1),note(true,67,2)]);
    for f in [261.63,329.63,392.] {
        assert!(level(&chord,f)>0.004, "missing {f} Hz");
    }
    let [split,_] = host.play(fs,0.5,vec![note(false,64,0)]);
    assert!(level(&split,329.63)<0.1*level(&chord,329.63));
    assert!(level(&split,261.63)>0.004 && level(&split,392.)>0.004);
    let [single,_] = host.play(fs,0.5,vec![param(host.param_id("Connected"),0.)]);
    assert!(level(&single,261.63)<0.1*level(&chord,261.63));
}

#[cfg(feature = "harmonica")]
#[test]
fn phrasing_follows_an_overlap_and_stays_silent_after_release() {
    for fs in [44100.,48000.,96000.] {
        let mut host=Instance::new();
        host.activate(fs);
        let id=host.param_id("Phrasing");
        let [first,_]=host.play(fs,0.28,vec![param(id,1.),param(host.param_id("Reed Independence"),1.),param(host.param_id("Vocal Tract"),1.),note(true,67,123)]);
        assert_eq!(rms(&first[..123]),0.);
        assert!(rms(&first)>0.01);
        host.play(fs,0.023,vec![note(true,71,0)]);
        let [legato,_]=host.play(fs,0.45,vec![note(false,67,0)]);
        assert!(cents(pitch(&legato,fs),493.88).abs()<22.);
        let [manual,_]=host.play(fs,0.5,vec![midi([0xe0,0,0],0)]);
        assert!(cents(pitch(&manual,fs),440.).abs()<16.);
        let [tail,_]=host.play(fs,1.2,vec![note(false,71,0)]);
        assert_eq!(rms(&tail[tail.len()-2000..]),0.);
    }
}

#[cfg(feature = "harmonica")]
#[test]
fn bend_feel_changes_low_draw_only_with_player_enabled() {
    let take = |motor: f64, feel: f64, key: i16| {
        let mut h = Instance::new();
        h.activate(48000.);
        h.play(48000., 0.4, vec![
            param(h.param_id(if cfg!(feature="harmonica-v1") {"Bend Posture"} else {"Neural Player"}), motor),
            param(h.param_id("Bend Feel"), feel),
            note(true, key, 128),
        ])[0].clone()
    };
    assert_eq!(take(0., 0., 69), take(0., 1., 69));
    assert_eq!(take(1., 0., 72), take(1., 1., 72));
    let a = take(1., 0., 69);
    let b = take(1., 1., 69);
    assert!(a[..7200].iter().zip(&b).any(|(x,y)| (x-y).abs()>0.01));
}

#[cfg(feature = "harmonica")]
#[test]
fn phrase_flow_responds_only_after_a_connected_join() {
    let take = |amount| {
        let mut h = Instance::new();
        h.activate(48000.);
        let mut first=h.play(48000., 0.25, vec![
            param(h.param_id(if cfg!(feature="harmonica-v1") {"Bend Posture"} else {"Neural Player"}),1.),
            param(h.param_id("Phrasing"),1.),
            param(h.param_id("Phrase Flow"),amount),
            note(true, 67, 96),
        ])[0].clone();
        let second=h.play(48000., 0.4, vec![note(false,67,0), note(true,81,144)]);
        first.extend_from_slice(&second[0]);
        first
    };
    let a=take(0.);
    let b=take(1.);
    assert_eq!(&a[..12144],&b[..12144]);
    assert!(a[12144..18000].iter().zip(&b[12144..18000]).any(|(u,v)| (u-v).abs()>0.01));
}

#[cfg(feature = "harmonica")]
#[test]
fn run_shape_moves_the_treble_hand() {
    let take = |amount| {
        let mut h = Instance::new();
        h.activate(48000.);
        h.play(48000., 0.25, vec![
            param(h.param_id(if cfg!(feature="harmonica-v1") {"Bend Posture"} else {"Neural Player"}), 1.),
            param(h.param_id("Phrasing"), 1.),
            param(h.param_id("Run Shape"), amount),
            note(true, 84, 96),
        ])[0].clone()
    };
    let a = take(0.);
    let b = take(1.);
    assert!(a[4800..].iter().zip(&b[4800..]).any(|(u,v)| (u-v).abs() > 0.01));
}

#[cfg(feature = "harmonica-v1")]
#[test]
fn production_identity_tuning_latency_and_release() {
    let mut h = Instance::new();
    let fs = 48000.;
    h.activate(fs);
    assert!(h.params().iter().all(|(_, name, _)| !name.contains("Neural")));
    let id = h.param_id("D Harp");
    h.param_id("Amp");
    let [y, _] = h.play(fs, 0.6, vec![param(id, 1.), note(true, 72, 32)]);
    assert!(y[..32].iter().all(|&x| x == 0.));
    let attack = y.iter().position(|x| x.abs() > 0.001).unwrap() - 32;
    println!("attack at {attack} samples after note-on");
    assert!(attack < 2400);
    assert!(cents(pitch(&y, fs), 587.33).abs() < 16.);
    let [held, _] = h.play(fs, 0.5, vec![param(id, 0.)]);
    assert!(cents(pitch(&held, fs), 587.33).abs() < 16.);
    h.play(fs, 1.1, vec![note(false, 72, 0)]);
    let [c, _] = h.play(fs, 0.6, vec![note(true, 72, 0)]);
    assert!(cents(pitch(&c, fs), 523.25).abs() < 16.);
}

/// Run separately from the test suite to avoid measuring compiler load.
#[cfg(feature = "harmonica-v1")]
#[test]
#[ignore = "wall clock benchmark, run serially on the target Mac"]
fn callback_budget() {
    use std::time::Instant;
    let mut h = Instance::new();
    let fs = 48000.;
    h.activate(fs);
    let notes = vec![param(h.param_id("Bend Posture"), 1.), param(h.param_id("Reed Response"), 2.),
                     note(true, 60, 0), note(true, 64, 0), note(true, 67, 0)];
    h.play(fs, 0.25, notes);
    #[cfg(target_os = "macos")]
    fn thread_ns() -> u64 {
        unsafe extern "C" { fn clock_gettime_nsec_np(clock: u32) -> u64; }
        unsafe { clock_gettime_nsec_np(16) } // CLOCK_THREAD_CPUTIME_ID
    }
    #[cfg(target_os = "macos")]
    let mut cpu = Vec::with_capacity(3000);
    let mut times = Vec::with_capacity(3000);
    let budget = 128. / fs;
    for i in 0..3000 {
        let events = vec![midi([0xb0, 1, (i % 128) as u8], 0)];
        #[cfg(target_os = "macos")]
        let before = thread_ns();
        let start = Instant::now();
        let [audio, _] = h.play(fs, budget, events);
        times.push(start.elapsed().as_secs_f64() / budget);
        #[cfg(target_os = "macos")]
        cpu.push((thread_ns() - before) as f64 * 1e-9 / budget);
        assert_eq!(audio.len(), 128);
        assert!(audio.iter().all(|s| s.is_finite() && s.abs() < 1.));
        assert!(rms(&audio) > 0.0001);
    }
    #[cfg(target_os = "macos")]
    {
        cpu.sort_by(f64::total_cmp);
        println!("thread CPU / budget, median {:.3}, p99 {:.3}, max {:.3}, over budget {}/3000",
            cpu[1500], cpu[2970], cpu[2999], cpu.iter().filter(|&&x| x > 1.).count());
    }
    times.sort_by(f64::total_cmp);
    println!("128 frames at 48 kHz, elapsed / budget including host buffers, median {:.3}, p99 {:.3}, max {:.3}, over budget {}/3000",
        times[1500], times[2970], times[2999], times.iter().filter(|&&x| x > 1.).count());
}
