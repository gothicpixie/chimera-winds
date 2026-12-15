//! Map held MIDI keys to a single mouth. The latest key is the lead. Other
//! holes must share the air direction, with at most one tongue block.
use super::Key;
use chimera_winds::harmonica::{Direction, Embouchure, Fingering};

fn in_direction(key: Key, direction: Direction) -> Option<Fingering> {
    // G4 is both 2 draw and 3 blow.
    if key.midi == 67 && direction == Direction::Blow {
        return Fingering::new(3, direction);
    }
    (key.fingering.direction == direction).then_some(key.fingering)
}

pub(super) fn shape(held: &[Key], previous: Option<Key>) -> (Key, Option<Embouchure>) {
    let mut key = *held.last().unwrap();
    if key.midi == 67 && previous.is_some_and(|k| k.fingering.direction == Direction::Blow) {
        key.fingering = in_direction(key, Direction::Blow).unwrap();
    }
    if Fingering::overbend(key.midi).is_some() {
        return (key, None);
    }
    let lead = key.fingering;
    let mut mask = 1u16 << lead.hole;
    for &k in held.iter().rev().skip(1) {
        if Fingering::overbend(k.midi).is_some() { continue; }
        let Some(f) = in_direction(k, lead.direction) else {
            continue;
        };
        // Only the lead bends. Never substitute a straight note for a bent one.
        if f.bend != 0. || f.hole == lead.hole {
            continue;
        }
        let next = mask | (1 << f.hole);
        let lo = next.trailing_zeros();
        let hi = 15 - next.leading_zeros();
        if hi - lo >= 5 {
            continue;
        }
        // Count runs of exposed holes. Three runs would require two tongues.
        if (next & !(next << 1)).count_ones() <= 2 {
            mask = next;
        }
    }
    let first = mask.trailing_zeros() as u8;
    let last = (15 - mask.leading_zeros()) as u8;
    if first == last {
        return (key, None);
    }
    let mut span = Embouchure::new(first, last).unwrap();
    let gap = (((1u16 << (last + 1)) - 1) & !((1 << first) - 1)) & !mask;
    if gap != 0 {
        span = span
            .block(gap.trailing_zeros() as u8, (15 - gap.leading_zeros()) as u8)
            .unwrap();
    }
    (key, Some(span))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn key(midi: u8) -> Key {
        Key {
            midi,
            fingering: Fingering::from_midi(midi).unwrap(),
            velocity: 0.8,
        }
    }
    #[test]
    fn g_uses_the_matching_plate_and_a_split_blocks_the_middle() {
        let (g, c) = shape(&[key(60), key(64), key(67)], Some(key(64)));
        assert_eq!(g.fingering.hole, 3);
        assert_eq!(c, Embouchure::new(1, 3));
        assert_eq!(shape(&[key(67), key(64), key(60)], Some(key(64))).1, c);
        assert_eq!(
            shape(&[key(60), key(72)], Some(key(60))).1,
            Embouchure::new(1, 4).unwrap().block(2, 3)
        );
        assert_eq!(shape(&[key(62), key(67), key(71)], Some(key(67))).1, c);
        assert_eq!(shape(&[key(60), key(62)], Some(key(60))).1, None);
        assert_eq!(shape(&[key(60), key(96)], Some(key(60))).1, None);
        assert_eq!(shape(&[key(69), key(74)], Some(key(69))).1, None);
    }
}
