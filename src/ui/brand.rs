//! Six hand-lettered 5 × 7 glyphs. Each pixel maps to one terminal half-cell.
use super::cat::{PAPER, PEACH, Sprite};

pub const WIDTH: usize = 35;
pub const HEIGHT: usize = 7;
const GLYPHS: [[u8; HEIGHT]; 6] = [
    [
        0b10001, 0b11001, 0b11001, 0b10101, 0b10011, 0b10011, 0b10001,
    ],
    [0, 0, 0b01110, 0b10001, 0b11111, 0b10000, 0b01111],
    [0, 0, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
    [
        0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110,
    ],
    [0, 0, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111],
    [
        0b01000, 0b01000, 0b11110, 0b01000, 0b01000, 0b01001, 0b00110,
    ],
];

pub fn wordmark() -> Sprite {
    let mut mark = Sprite::blank(WIDTH, HEIGHT.next_multiple_of(2));
    for (i, letter) in GLYPHS.iter().enumerate() {
        for (y, row) in letter.iter().enumerate() {
            for x in 0..5 {
                if row & (16 >> x) != 0 {
                    mark.0[y][6 * i + x] = if i < 3 { PAPER } else { PEACH };
                }
            }
        }
    }
    mark
}
