//! A dry, mono C harmonica. Use a file name, optionally followed by "scale"
//! to hear the twenty straight notes from hole 1 blow to hole 10 draw.
//! Or pass a path to a tablature file as the second argument.
use chimera::anatomy::human::BodyMix;
use chimera::math::{TAU, sin};
use chimera_winds::harmonica::{
    Direction::{Blow, Draw},
    Embouchure, Fingering, Player,
};
const FS: usize = 48000;

type Row = (f64, f64, u8, chimera_winds::harmonica::Direction, f64, f64, f64, f64);

#[derive(Clone, Copy)]
struct Curve(f64, f64);

impl Curve {
    fn parse(value: &str) -> Option<Self> {
        let (a, b) = value.split_once('~').unwrap_or((value, value));
        let unit = |s: &str| s.parse::<f64>().ok().filter(|v| (0.0..=1.0).contains(v));
        Some(Self(unit(a)?, unit(b)?))
    }
    fn at(self, u: f64) -> f64 {
        self.0 + (self.1 - self.0) * (u * u * (3. - 2. * u))
    }
}

#[derive(Default, Clone, Copy)]
struct Gesture {
    shape: Option<Embouchure>,
    seal: Option<Curve>,
    width: Option<Curve>,
    curl: Option<Curve>,
    hollow: Option<Curve>,
    opening: Option<Curve>,
    round: Option<Curve>,
    tongue: Option<Curve>,
    joined: bool,
    carries: bool,
}

fn span(text: &str) -> Option<(u8, u8)> {
    let (a, b) = text.split_once('-').unwrap_or((text, text));
    Some((a.parse().ok()?, b.parse().ok()?))
}

fn gesture<'a>(fields: impl Iterator<Item = &'a str>, lead: u8) -> Option<Gesture> {
    let mut g = Gesture::default();
    let (mut lips, mut block) = (None, None);
    for item in fields {
        if item == "join" && !g.joined {
            g.joined = true;
            continue;
        }
        let (key, val) = item.split_once('=')?;
        match key {
            "holes" if lips.is_none() => lips = Some(span(val)?),
            "block" if block.is_none() => block = Some(span(val)?),
            "seal" if g.seal.is_none() => g.seal = Some(Curve::parse(val)?),
            "width" if g.width.is_none() => g.width = Some(Curve::parse(val)?),
            "curl" if g.curl.is_none() => g.curl = Some(Curve::parse(val)?),
            "hollow" if g.hollow.is_none() => g.hollow = Some(Curve::parse(val)?),
            "open" if g.opening.is_none() => g.opening = Some(Curve::parse(val)?),
            "round" if g.round.is_none() => g.round = Some(Curve::parse(val)?),
            "tongue" if g.tongue.is_none() => g.tongue = Some(Curve::parse(val)?),
            _ => return None,
        }
    }
    if (block.is_some() && lips.is_none()) || ((g.seal.is_some() || g.width.is_some()) && block.is_none()) {
        return None;
    }
    if let Some((a, b)) = lips {
        let mut shape = Embouchure::new(a, b)?;
        if let Some((x, y)) = block {
            shape = shape.block(x, y)?;
        }
        if !shape.supports(lead) {
            return None;
        }
        g.shape = Some(shape);
    }
    Some(g)
}

#[derive(Clone, Copy)]
struct Note {
    row: Row,
    g: Gesture,
}

fn read_tabs(path: &str) -> Result<Vec<Note>, String> {
    let data = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let mut notes: Vec<Note> = Vec::new();
    let mut previous = 0.;
    for (index, row) in data.lines().enumerate() {
        let row = row.split('#').next().unwrap().trim();
        if row.is_empty() {
            continue;
        }
        let error = || {
            format!(
                "{path}:{}: expected time, duration, signed hole, two bend depths, breath, spread",
                index + 1
            )
        };
        let mut fields = row.split_whitespace();
        let mut read = || {
            fields
                .next()
                .and_then(|x| x.parse::<f64>().ok())
                .filter(|x| x.is_finite())
                .ok_or_else(error)
        };
        let (start, len, hole, down, end, pressure, width) = (read()?, read()?, read()?, read()?, read()?, read()?, read()?);
        let side = if hole < 0. { Draw } else { Blow };
        let reed = Fingering::new(hole.abs() as u8, side).ok_or_else(error)?;
        if hole.fract() != 0.
            || start + 1e-8 < previous
            || len < 0.002
            || start + len > 3600.
            || ![down, end].iter().all(|v| (0.0..=reed.max_bend()).contains(v))
            || ![pressure, width].iter().all(|v| (0.0..=1.0).contains(v))
        {
            return Err(error());
        }
        let invalid = || format!("{path}:{}: invalid mouth shape or join", index + 1);
        let g = gesture(fields, reed.hole).ok_or_else(invalid)?;
        if g.shape.is_some() && width != 0. {
            return Err(format!("{path}:{}: use zero spread with holes=", index + 1));
        }
        if g.joined {
            let prior = notes.last_mut().ok_or_else(invalid)?;
            if (start - previous).abs() > 1e-8 || prior.row.3 != side {
                return Err(invalid());
            }
            prior.g.carries = true;
        }
        notes.push(Note {
            row: (start, len, reed.hole, side, down, end, pressure, width),
            g,
        });
        previous = start + len;
    }
    if notes.is_empty() {
        return Err(format!("{path}: no notes"));
    }
    Ok(notes)
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let path = args.next().unwrap_or_else(|| "harmonica.wav".into());
    let input = args.next();
    if args.next().is_some() || !path.to_ascii_lowercase().ends_with(".wav") {
        return Err("usage: harmonica OUTPUT.wav [scale | SCORE.tab]".into());
    }
    let scale = input.as_deref() == Some("scale");
    let mut player = Player::new(FS as f64, BodyMix::MALE);
    // Time, gate, hole, direction, attack and final bend, breath, adjacent hole.
    let mut notes = vec![
        (0.10, 0.78, 2, Draw, 0.32, 0.0, 0.77, 0.09),
        (0.94, 0.33, 3, Draw, 1.82, 0.82, 0.76, 0.02),
        (1.29, 1.05, 4, Draw, 1.0, 0.0, 0.89, 0.07),
        (2.49, 0.22, 4, Blow, 0., 0., 0.69, 0.04),
        (2.77, 0.57, 3, Draw, 0.89, 2.0, 0.79, 0.),
        (3.35, 1.32, 2, Draw, 0.04, 0.17, 0.83, 0.08),
        (5.10, 0.23, 4, Blow, 0., 0., 0.69, 0.84),
        (5.40, 0.25, 4, Draw, 0., 0., 0.76, 0.93),
        (5.89, 0.15, 4, Blow, 0., 0., 0.57, 0.85),
        (6.11, 0.47, 4, Draw, 0.27, 0., 0.87, 0.72),
        (6.74, 0.21, 3, Draw, 1.13, 0.84, 0.81, 0.18),
        (7.04, 1.09, 4, Draw, 1., 0.01, 0.86, 0.09),
        (8.16, 0.26, 4, Blow, 0., 0., 0.72, 0.),
        (8.49, 0.59, 3, Draw, 0.74, 2., 0.78, 0.),
        (9.10, 1.49, 2, Draw, 0.03, 0.05, 0.76, 0.05),
    ];
    if scale {
        notes.clear();
        for i in 0..20 {
            notes.push((
                i as f64 * 0.5,
                0.39,
                i / 2 + 1,
                if i % 2 == 0 { Blow } else { Draw },
                0.,
                0.,
                0.83,
                0.,
            ));
        }
    }
    let mut notes: Vec<_> = notes
        .into_iter()
        .map(|row| Note {
            row,
            g: Gesture::default(),
        })
        .collect();
    let mut seconds = if scale { 10. } else { 12. };
    if let Some(path) = input.filter(|_| !scale) {
        notes = read_tabs(&path)?;
        let last = notes.last().unwrap().row;
        seconds = (last.0 + last.1 + 0.7).ceil();
    }
    let output =
        std::fs::File::create_new(&path).map_err(|err| format!("cannot create {path}: {err}. Choose a new WAV path."))?;
    let mut out = vec![0.0; (seconds * FS as f64) as usize];
    let mut phrases = notes.iter().peekable();
    let mut onset = 0.;
    for (i, block) in out.chunks_mut(96).enumerate() {
        let t = i as f64 * 0.002;
        while phrases.peek().is_some_and(|note| t >= note.row.0 + note.row.1) {
            phrases.next();
        }
        if let Some(&&Note {
            row: (at, dur, hole, side, down, end, force, spread),
            g,
        }) = phrases.peek().filter(|n| t >= n.row.0)
        {
            if !g.joined {
                onset = at;
            }
            let elapsed = t - onset;
            let age = t - at;
            let u = age / dur;
            let f = ((u - 0.08) / 0.44).clamp(0., 1.);
            let rise = f * f * (3. - 2. * f);
            let pulse = sin(TAU * (4.87 * elapsed + 0.071 * sin(elapsed * 11.4 + onset) + 0.13 * t));
            let tail = if g.carries { 0. } else { ((u - 0.77) / 0.23).clamp(0., 1.) };
            let vib = (elapsed * 2.3).min(1.) * pulse;
            let key = Fingering::new(hole, side).unwrap();
            player.set_tongue_width(g.width.map_or(1., |v| v.at(u)));
            if let Some(shape) = g.shape {
                player.play_chord(key, shape, g.seal.map_or(1., |v| v.at(u)))?;
            } else {
                player.play(key);
                if !scale {
                    player.set_spread(spread + (0.47 - spread) * (1. - elapsed / 0.061).max(0.));
                }
            }
            player.set_bend(down + (end - down) * rise + if scale { 0. } else { 0.176 * vib + 0.19 * tail });
            player.set_breath(
                force
                    * if scale {
                        1.
                    } else {
                        0.90 + 0.137 * vib - 0.08 * u - 0.32 * tail
                    },
            );
            if !scale {
                player.set_blade(g.curl.map_or(0., |v| v.at(u)), g.hollow.map_or(0., |v| v.at(u)));
                player.set_lips(g.opening.map_or(0.5, |v| v.at(u)), g.round.map_or(0.5, |v| v.at(u)));
                player.set_mouth(g.tongue.map_or(0.36 + 0.24 * rise + 0.07 * vib, |v| v.at(u)));
                player.set_cup(0.48 + 0.24 * sin(6.63 * t + 1.07) + 0.131 * vib);
            }
        } else {
            player.set_breath(0.);
        }
        player.render(block);
    }
    assert!(out.iter().all(|x| x.is_finite()));
    write_wav(output, &out, FS as u32).map_err(|err| format!("{path}: {err}"))
}

/// 32-bit float mono WAV.
fn write_wav(mut file: std::fs::File, x: &[f32], rate: u32) -> std::io::Result<()> {
    use std::io::Write;
    let mut b = Vec::with_capacity(44 + 4 * x.len());
    let data = (4 * x.len()) as u32;
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&3u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&rate.to_le_bytes());
    b.extend_from_slice(&(rate * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data.to_le_bytes());
    for s in x {
        b.extend_from_slice(&s.to_le_bytes());
    }
    file.write_all(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_shapes_and_reject_ambiguous_gestures() {
        let read = |s: &str| gesture(s.split_whitespace(), 4);
        let g = read("holes=1-4 block=2-3 width=0~1 open=.4 round=.8 tongue=.1~.9 join").unwrap();
        assert_eq!(g.width.unwrap().at(0.5), 0.5);
        assert!(g.joined);
        for bad in [
            "block=2-3",
            "holes=1-4 block=4",
            "holes=1-4 seal=.5",
            "holes=1-3",
            "holes=1-4 block=2-5",
            "round=1.1",
            "tongue=NaN",
            "open=.1~",
            "join join",
            "curl=1 curl=0",
            "hollow=2",
            "width=1",
            "holes=1-4 block=2-3 width=1~2",
        ] {
            assert!(read(bad).is_none(), "{bad}");
        }
    }
}
