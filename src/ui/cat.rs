//! Neo is the same tabby at every size. The pose is shared by all renderers.
use crate::agent::Mood;
pub type Rgb = u32;
pub const SIDE: usize = 100;
pub const MIN_SIDE: usize = 16;
pub const NIGHT: Rgb = 0x101320;
pub const PEACH: Rgb = 0xffb267;
pub const MINT: Rgb = 0x79e4d4;
pub const PINK: Rgb = 0xff829c;
pub const GOLD: Rgb = 0xffda84;
pub const PAPER: Rgb = 0xfff2d9;
/// Six columns, including whiskers. Also readable on a monochrome terminal.
pub fn tiny(m: Mood) -> &'static str {
    match m {
        Mood::Idle => "=^.^= ",
        Mood::Think => "=o.o=…",
        Mood::Read => "=v.v= ",
        Mood::Type => "=>.<=_",
        Mood::Test => "=o.o=✓",
        Mood::Listen => "=O.O=)",
        Mood::Transcribe => "=o.o=~",
        Mood::Ask => "=o.o=?",
        Mood::Happy => "=^v^=!",
        Mood::Error => "=T.T=!",
        Mood::Pet => "=^.^=♥",
        Mood::Sleep => "=-.-=z",
    }
}

pub(super) mod blocks;
mod expression;
mod portrait;
mod signals;
pub use portrait::DETAIL;
pub(crate) use portrait::{Image, PALETTE, image};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sprite(pub Vec<Vec<Rgb>>);

impl Sprite {
    pub(super) fn blank(width: usize, height: usize) -> Self {
        Self(vec![vec![0; width]; height])
    }

    pub fn width(&self) -> usize {
        self.0[0].len()
    }

    pub fn height(&self) -> usize {
        self.0.len()
    }

    fn dot(&mut self, x: i32, y: i32, color: Rgb) {
        if let Some(row) = self.0.get_mut(y as usize)
            && let Some(pixel) = row.get_mut(x as usize)
        {
            *pixel = color;
        }
    }
}

/// The complete portrait, including the texture of the supplied capture.
pub fn draw(mood: Mood, tick: u64, still: bool) -> Sprite {
    portrait(DETAIL, mood, tick, still, 0)
}

/// A copy for the gallery. The terminal uses the indexed frame directly.
pub fn portrait(side: usize, mood: Mood, tick: u64, still: bool, level: u8) -> Sprite {
    assert!((MIN_SIDE..=DETAIL).contains(&side));
    let dots = image(mood, tick, still, level, false).resized(side);
    Sprite(
        dots.chunks_exact(side)
            .map(|row| {
                row.iter()
                    .map(|&i| if i == 0 { 0 } else { PALETTE[i as usize] })
                    .collect()
            })
            .collect(),
    )
}
