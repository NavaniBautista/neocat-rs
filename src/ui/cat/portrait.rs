//! The original KL capture sampled at five points along each edge of its
//! pixel-art grid. The BMP is an uncompressed, top-down 8-bit texture. It
//! stays in the executable, with no decoder, file access or external process.
use super::{GOLD, MINT, NIGHT, PAPER, PINK, Rgb, SIDE, Sprite, expression::Pose, signals};
use crate::agent::Mood;
use std::{cell::RefCell, sync::Arc};

pub const DETAIL: usize = 500;
const UNIT: usize = DETAIL / SIDE;
const DATA: usize = 54 + 256 * 4;
const BMP: &[u8; DATA + DETAIL * DETAIL] = include_bytes!("kl.bmp");
const FUR_COLORS: usize = 81; // Includes the background at index zero.
pub(super) const INK: Rgb = 0x040203;
pub(super) const SHINE: Rgb = 0xfcfcf9;
const PATCHES: &[u8] = b"#stopyWc";
const PAINT: &[Rgb] = &[
    INK, 0x7e7a77, 0x21949e, 0xa96d3d, 0xc39784, 0xcfb346, SHINE, 0xe3d5b7, MINT, PAPER, GOLD,
    PINK, 0xf55a78, 0xa3afc8, 0x8091b4,
];

pub(super) fn color(code: u8) -> Rgb {
    PAINT[PATCHES.iter().position(|&c| c == code).expect("eye color")]
}

pub(crate) const PALETTE: [Rgb; FUR_COLORS + PAINT.len()] = {
    let mut table = [0; FUR_COLORS + PAINT.len()];
    table[0] = NIGHT;
    let mut i = 1;
    while i < FUR_COLORS {
        let p = 54 + i * 4;
        table[i] = u32::from_le_bytes([BMP[p], BMP[p + 1], BMP[p + 2], 0]);
        i += 1;
    }
    while i < table.len() {
        table[i] = PAINT[i - FUR_COLORS];
        i += 1;
    }
    table
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Image(pub Arc<[u8]>);

impl Image {
    fn new(mood: Mood, pose: Pose, tick: u64, level: u8, zoom: bool) -> Self {
        let mut dots = BMP[DATA..].to_vec();
        if pose.changes_eyes() {
            let mut eyes = Sprite::blank(SIDE, SIDE);
            pose.eyes(&mut eyes);
            overlay(&mut dots, &eyes);
        }
        pose.move_parts(&mut dots);
        if zoom {
            // Crop around the head before placing the status marks. This
            // also magnifies the eyes when width limits a tall terminal.
            let src = dots;
            dots = Vec::with_capacity(DETAIL * DETAIL);
            for y in 0..DETAIL {
                let start = (y * 4 / 5) * DETAIL + 19 * UNIT;
                dots.extend((0..DETAIL).map(|x| src[start + x * 4 / 5]));
            }
        }
        if mood != Mood::Idle {
            let mut marks = Sprite::blank(SIDE, SIDE);
            signals::paint(&mut marks, mood, tick, level, zoom);
            overlay(&mut dots, &marks);
        }
        Self(dots.into())
    }

    // Pixel centers, so the two sides of a feature remain symmetric at
    // fractional zoom levels. Index zero is transparent in SVG exports.
    pub(crate) fn resized(&self, side: usize) -> Arc<[u8]> {
        if side == DETAIL {
            return self.0.clone();
        }
        let map: Vec<_> = (0..side)
            .map(|x| (x * 2 + 1) * DETAIL / (side * 2))
            .collect();
        let mut scaled = Vec::with_capacity(side * side);
        for &y in &map {
            let row = &self.0[y * DETAIL..(y + 1) * DETAIL];
            scaled.extend(map.iter().map(|&x| row[x]));
        }
        scaled.into()
    }
}

fn overlay(dots: &mut [u8], layer: &Sprite) {
    for (y, row) in layer.0.iter().enumerate() {
        for (x, &paint) in row.iter().enumerate() {
            if paint == 0 {
                continue;
            }
            let index = FUR_COLORS + PAINT.iter().position(|&c| c == paint).expect("pose color");
            for dy in 0..UNIT {
                let start = (y * UNIT + dy) * DETAIL + x * UNIT;
                dots[start..start + UNIT].fill(index as u8);
            }
        }
    }
}

// Both the fallback renderer and Sixel use the same frame. Keep just the
// latest pose, including while the user is typing or a still pose is held.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Key(Mood, Pose, u64, u8, bool);

pub(crate) fn image(mood: Mood, tick: u64, still: bool, level: u8, zoom: bool) -> Image {
    thread_local! {
        static LAST: RefCell<Option<(Key, Image)>> = const { RefCell::new(None) };
    }
    let t = if still { 0 } else { tick };
    let level = if still || mood != Mood::Listen {
        0
    } else {
        level
    };
    let pose = Pose::at(mood, t);
    let cue = match mood {
        Mood::Idle | Mood::Listen | Mood::Read | Mood::Test | Mood::Ask | Mood::Error => 0,
        _ => t,
    };
    let key = Key(mood, pose, cue, level, zoom);
    LAST.with_borrow_mut(|last| {
        if let Some((prev, frame)) = last
            && *prev == key
        {
            return frame.clone();
        }
        let frame = Image::new(mood, pose, t, level, zoom);
        *last = Some((key, frame.clone()));
        frame
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_textura_indexada_conserva_los_detalles_del_original() {
        assert_eq!(&BMP[..2], b"BM");
        let field = |at: usize| i32::from_le_bytes(BMP[at..at + 4].try_into().unwrap());
        assert_eq!(field(10), DATA as i32);
        assert_eq!((field(18), field(22)), (DETAIL as i32, -(DETAIL as i32)));
        assert_eq!((BMP[28], field(30)), (8, 0));
        assert!(BMP[DATA..].iter().all(|&c| usize::from(c) < FUR_COLORS));
        let still = image(Mood::Idle, 95, true, 0, false);
        assert!(still.0.as_ref() == &BMP[DATA..]);
        let outline = include_str!("tabby.txt").lines().flat_map(str::bytes);
        let grid = still.resized(SIDE);
        assert!(outline.map(|c| c == b'.').eq(grid.iter().map(|&c| c == 0)));
        // Each five-by-five patch corresponds to an original pixel-art
        // square. Many of them contain multiple shades, even at rest.
        let detail = still
            .0
            .as_chunks::<UNIT>()
            .0
            .iter()
            .filter(|row| row.iter().any(|p| *p != row[0]))
            .count();
        assert!(detail > 6000);
    }

    #[test]
    fn las_doce_poses_permanecen_quietas_con_movimiento_reducido() {
        use Mood::*;
        for mood in [
            Idle, Think, Read, Type, Test, Listen, Transcribe, Ask, Happy, Error, Pet, Sleep,
        ] {
            let start = image(mood, 0, false, 0, false);
            assert!(start == image(mood, 57, true, 10, false), "{mood:?}");
            assert_eq!(start.0.len(), DETAIL * DETAIL);
            assert!(start.0.iter().all(|&c| usize::from(c) < PALETTE.len()));
        }
        assert!(image(Idle, 0, false, 0, false) != image(Idle, 19, false, 0, false));
    }
}
