//! Status cues sit behind the near ear or between the ears in close-up.
use super::{GOLD, MINT, PAPER, PINK, Sprite};
use crate::agent::Mood;

pub(super) fn paint(frame: &mut Sprite, mood: Mood, t: u64, level: u8, zoom: bool) {
    use Mood::*;
    let unit = 2;
    let mut stamp = |cx: i32, cy: i32, rows: &[&str], ink: u32| {
        let (cx, cy) = if zoom {
            (cx + 39, (cy - 13).max(4))
        } else {
            (cx, cy)
        };
        let left = cx - rows[0].len() as i32 * unit / 2;
        let top = cy - rows.len() as i32 * unit / 2;
        for (y, row) in rows.iter().enumerate() {
            for (x, mark) in row.bytes().enumerate() {
                let color = match mark {
                    b'#' => ink,
                    b'+' => PAPER,
                    _ => continue,
                };
                for j in 0..unit {
                    for i in 0..unit {
                        frame.dot(left + x as i32 * unit + i, top + y as i32 * unit + j, color);
                    }
                }
            }
        }
    };
    let star = &[".#.", "###", ".#."];
    let heart = &["#.#", "###", ".#."];
    match mood {
        Idle => {}
        Think => {
            for i in 0..3 {
                let raised = i == (t / 3 % 5) as i32 - 1;
                stamp(
                    4 + i * 8,
                    if raised { 21 } else { 26 },
                    &["##", "##"],
                    if raised { PAPER } else { GOLD },
                );
            }
        }
        Read => stamp(
            12,
            26,
            &[
                "++...++", "+++.+++", "++.#.++", "+++#+++", "###+###", "..###..",
            ],
            MINT,
        ),
        Type => {
            stamp(8, 26, &["#..", ".#.", "..#", ".#.", "#.."], MINT);
            if t % 8 < 5 {
                stamp(18, 32, &["###"], PAPER);
            }
        }
        Test => stamp(
            12,
            26,
            &[
                "......#", ".....##", "#...##.", "##.##..", ".###...", "..#....",
            ],
            MINT,
        ),
        Listen => {
            let bars: &[i32] = &[1, 4, 7, 3, 1];
            for (i, length) in bars.iter().enumerate() {
                let height = (length + i32::from(level.min(10)) / 3).min(9) as usize;
                stamp(2 + i as i32 * 5, 26, &["#"; 9][..height], MINT);
            }
        }
        Transcribe => {
            stamp(12, 26, &["#####", ".....", "####.", ".....", "###.."], MINT);
            if t % 8 < 5 {
                stamp(19, 32, &["#"], PAPER);
            }
        }
        Ask => stamp(
            12,
            26,
            &[
                ".###.", "#...#", "....#", "...#.", "..#..", ".....", "..#..",
            ],
            GOLD,
        ),
        Happy => {
            stamp(12, 25, &["..#..", "..#..", "#####", "..#..", "..#.."], GOLD);
            if !zoom && t % 16 < 11 {
                stamp(19, 12, star, PAPER);
                stamp(5, 36, star, MINT);
            }
        }
        Error => stamp(12, 26, &["##", "##", "##", "##", "..", "##"], PINK),
        Pet => {
            let y = if zoom {
                30 - t.min(9) as i32
            } else {
                31 - (t.min(9) as i32 * 3 / 2)
            };
            let shape = &[
                ".##.##.", "#+#####", "#######", ".#####.", "..###..", "...#...",
            ];
            stamp(11, y, shape, PINK);
            if t < 9 {
                stamp(if zoom { 22 } else { 19 }, y - 12, heart, 0xf55a78);
            }
        }
        Sleep => {
            let rise = (t / 8 % 3) as i32;
            stamp(
                10,
                21 - 2 * rise,
                &["#####", "...#.", "..#..", ".#...", "#####"],
                0xa3afc8,
            );
            if !zoom {
                stamp(19, 34 - rise, &["###", ".#.", "###"], 0x8091b4);
            }
        }
    }
}
