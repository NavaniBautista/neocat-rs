//! A separate, deliberately legible 21 × 18 drawing for compact terminals.
use super::cat::{GOLD, MINT, PAPER, PEACH, PINK, Sprite};
use crate::agent::Mood;
pub fn compact(m: Mood, tick: u64, still: bool) -> Sprite {
    use Mood::*;
    let mut s = Sprite::default();
    let t = if still { 0 } else { tick };
    let body = [
        "   r           r     ",
        "   ror       ror     ",
        "   rporrrrrrropr     ",
        "   rppoosoosoopr     ",
        "  roooosososoooor    ",
        "  rooooooooooooor    ",
        "  rooooooooooooor    ",
        "  roooooowoooooor    ",
        "   roopwwnwwpoor  w  ",
        "    rowwwwwwwoor wow ",
        "     rwwwwwwwrr  ror ",
        "      rtttttr    ros ",
        "     roowgwoor   ror ",
        "    rsowwwwwoor oso  ",
        "    roowwwwwosrsor   ",
        "    rwwwrwrwwwror    ",
        "     rrr r rrrr      ",
        "    .............    ",
    ];
    let mut plot = |x: usize, y: usize, c: u32| {
        s.0[y * 2][x * 2] = c;
    };
    for (y, row) in body.iter().enumerate() {
        for (x, v) in row.bytes().enumerate() {
            let c = match v {
                b'r' => 0x9c4b41,
                b'o' => PEACH,
                b'w' => PAPER,
                b's' => 0xdf6839,
                b'p' => 0xff8991,
                b'n' => 0xe15473,
                b't' => MINT,
                b'g' => GOLD,
                b'.' => 0x292d49,
                _ => continue,
            };
            plot(x, y, c);
        }
    }
    let ink = 0x382136;
    let blink = matches!(m, Pet | Happy | Sleep) || matches!(t % 49, 37 | 38);
    for x in [5, 12] {
        if blink {
            plot(x, 6, ink);
            plot(x + 1, 6, ink);
            plot(x + 2, if m == Sleep { 5 } else { 7 }, ink);
        } else {
            plot(x, 5, PAPER);
            plot(x + 1, 5, ink);
            plot(x, 6, ink);
            plot(x + 1, 6, ink);
            plot(x, 7, ink);
            plot(x + 1, 7, ink);
        }
    }
    if matches!(m, Listen | Ask | Happy | Error) {
        plot(9, 9, ink);
        plot(9, 10, ink);
    } else {
        plot(8, 9, ink);
        plot(10, 9, ink);
    }
    if matches!(m, Type | Test | Transcribe | Read) {
        for y in 11..=16 {
            for x in 4..=14 {
                plot(x, y, if y == 16 { 0xabbcd9 } else { 0x4f628b });
            }
        }
        for (x, y) in [(7, 12), (8, 13), (7, 14), (10, 14), (11, 14)] {
            plot(x, y, MINT);
        }
    }
    if m == Pet {
        for (x, y) in [(17, 0), (19, 0), (17, 1), (18, 1), (19, 1), (18, 2)] {
            plot(x, y, PINK);
        }
    } else if matches!(m, Ask | Error) {
        for i in [1, 2, 3, 5] {
            plot(18, i, if m == Ask { GOLD } else { PINK })
        }
    } else {
        for (x, y) in [(18, 2), (19, 2), (20, 2), (19, 1), (19, 3)] {
            plot(x, y, MINT);
        }
    }
    s
}
