use chimera::anatomy::human::BodyMix;
use chimera_winds::harmonica::{Direction, Fingering, Player};
use std::io::{self, BufRead};
fn main() {
    let rows: Vec<_> = io::stdin().lock().lines().map(|l| l.unwrap()).collect();
    std::thread::scope(|scope| {
        for part in rows.chunks(rows.len().div_ceil(5)) {
            scope.spawn(move || {
                for row in part {
                    let fields: Vec<_> = row.split_whitespace().collect();
                    let x: Vec<f64> = fields[1..].iter().map(|s| s.parse().unwrap()).collect();
                    let mut p = Player::new(48000., BodyMix::MALE);
                    p.play(Fingering::new(x[0] as u8, Direction::Blow).unwrap());
                    p.set_reed_response([x[2], x[3], x[4], x[5]]);
                    p.set_breath(x[1]);
                    let mut y = vec![0f32; (x[6] * 48000.) as usize];
                    p.render(&mut y);
                    std::fs::write(
                        fields[0],
                        y.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>(),
                    )
                    .unwrap();
                }
            });
        }
    });
}
