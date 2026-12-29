use super::cat::{self, NIGHT, PAPER, Rgb, Sprite};
use crate::store::clean;
use crossterm::{
    cursor::{Hide, MoveTo, Show},
    queue,
    style::{Attribute, Color, Print, SetAttribute, SetBackgroundColor, SetForegroundColor},
    terminal::{BeginSynchronizedUpdate, Clear, ClearType, EndSynchronizedUpdate},
};
use std::{
    cmp::min,
    io::{self, Write},
};
use unicode_segmentation::UnicodeSegmentation;

pub const TEXT: Rgb = 0xdfe5f1;
pub const SUB: Rgb = 0xa3afc8;
pub const EDGE: Rgb = 0x303950;
pub const FIELD: Rgb = 0x1b2235;
pub const SOFT: Rgb = 0x8091b4;
pub const LILAC: Rgb = 0xc4aeff;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub ch: String,
    pub fg: Rgb,
    pub bg: Rgb,
    pub bold: bool,
}
impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: " ".into(),
            fg: TEXT,
            bg: NIGHT,
            bold: false,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit {
    Cat,
    Zoom,
    Context,
    Model,
    Help,
    Voice,
    Submit,
    Focus,
    Select(usize),
    Motion,
    Think,
    Web,
    Tracking,
    Auto,
    EnableAuto,
    Read,
    Stop,
    Close,
    Reject,
    Commands,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Region {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
    pub action: Hit,
}
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    pub w: usize,
    pub h: usize,
    pub rows: Vec<Vec<Cell>>,
    pub cursor: Option<(usize, usize)>,
    pub zones: Vec<Region>,
    pub scroll_max: usize,
    pub mono: bool,
    pub(super) picture: Option<super::sixel::Picture>,
}
pub fn cell_width(g: &str) -> usize {
    let Some(c) = g.chars().next() else { return 0 };
    if g.contains('\u{fe0f}')
        || matches!(c as u32,0x1100..=0x115f|0x2329|0x232a|0x2e80..=0xa4cf|0xac00..=0xd7a3|
            0xf900..=0xfaff|0xfe10..=0xfe19|0xfe30..=0xfe6f|0xff01..=0xff60|0xffe0..=0xffe6|0x1f000..=0x1faff|0x20000..=0x3fffd)
    {
        2
    } else {
        1
    }
}
pub fn width(s: &str) -> usize {
    s.graphemes(true).map(cell_width).sum()
}
pub fn fit(s: &str, w: usize) -> String {
    if width(s) <= w {
        return s.into();
    }
    if w == 0 {
        return String::new();
    }
    let mut out = String::new();
    let mut len = 0;
    for g in s.graphemes(true) {
        if len + cell_width(g) >= w {
            break;
        }
        len += cell_width(g);
        out.push_str(g);
    }
    out.push('…');
    out
}
pub fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let text = clean(s).replace('\t', "    ");
    for l in text.split('\n') {
        let mut row = String::new();
        let mut col = 0;
        for g in l.graphemes(true) {
            let n = cell_width(g);
            if col + n > width.max(2) {
                lines.push(std::mem::take(&mut row));
                col = 0;
            }
            row.push_str(g);
            col += n;
        }
        lines.push(row);
    }
    lines
}
/// Prefer a space for prose. Long links still wrap at grapheme boundaries.
/// Diff and command previews use the exact column-based wrapper above.
pub fn wrap_prose(s: &str, columns: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let text = clean(s).replace('\t', "    ");
    for paragraph in text.split('\n') {
        let mut rest = paragraph;
        loop {
            let mut used = 0;
            let mut space = None;
            let mut end = rest.len();
            for (i, g) in rest.grapheme_indices(true) {
                if g == " " && i > 0 {
                    space = Some(i);
                }
                used += cell_width(g);
                if used > columns.max(2) {
                    end = space.unwrap_or(i);
                    break;
                }
            }
            if end == rest.len() {
                lines.push(rest.to_owned());
                break;
            }
            let part = rest[..end].trim_end_matches(' ');
            if !part.is_empty() {
                lines.push(part.to_owned());
            }
            rest = rest[end..].trim_start_matches(' ');
            if rest.is_empty() {
                break;
            }
        }
    }
    lines
}
impl Frame {
    pub fn new(w: usize, h: usize, mono: bool) -> Self {
        let (w, h) = (w.clamp(1, 500), h.clamp(1, 200));
        Self {
            w,
            h,
            rows: vec![vec![Cell::default(); w]; h],
            cursor: None,
            zones: vec![],
            scroll_max: 0,
            mono,
            picture: None,
        }
    }
    pub fn region(&mut self, x: usize, y: usize, w: usize, h: usize, action: Hit) {
        self.zones.push(Region { x, y, w, h, action });
    }
    pub fn hit(&self, x: usize, y: usize) -> Option<Hit> {
        self.zones
            .iter()
            .rev()
            .find(|r| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)
            .map(|r| r.action)
    }
    pub fn bg(&mut self, x: usize, y: usize, w: usize, h: usize, color: Rgb) {
        for row in self.rows.iter_mut().skip(y).take(h) {
            for cell in row.iter_mut().skip(x).take(w) {
                cell.bg = color;
            }
        }
    }
    pub fn text(&mut self, x: usize, y: usize, text: &str, fg: Rgb, bold: bool) {
        if y >= self.h || x >= self.w {
            return;
        }
        let mut col = x;
        for g in text.graphemes(true) {
            let n = cell_width(g);
            if col + n > self.w {
                break;
            }
            if g.chars().any(|c| c.is_control()) {
                continue;
            }
            let cell = &mut self.rows[y][col];
            cell.ch = g.into();
            cell.fg = fg;
            cell.bold = bold;
            if n == 2 {
                self.rows[y][col + 1].ch.clear();
            }
            col += n;
        }
    }
    pub fn centered(&mut self, x: usize, y: usize, w: usize, s: &str, fg: Rgb, bold: bool) {
        let s = fit(s, w);
        self.text(x + w.saturating_sub(width(&s)) / 2, y, &s, fg, bold);
    }
    pub fn button(&mut self, x: usize, y: usize, label: &str, fg: Rgb, hit: Hit) {
        self.text(x, y, label, fg, true);
        self.region(x, y, width(label), 1, hit);
    }
    pub(super) fn cat(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        image: Option<&cat::Image>,
        mood: crate::agent::Mood,
    ) {
        let h = w / 2;
        if let Some(image) = image {
            for (i, (glyph, fg, bg)) in image.blocks(w).into_iter().enumerate() {
                let cell = &mut self.rows[y + i / w][x + i % w];
                cell.ch.clear();
                cell.ch.push(glyph);
                cell.fg = fg;
                cell.bg = bg;
            }
        } else {
            for (i, s) in [
                "  /\\_/\\  ",
                cat::tiny(mood),
                "  > ^ <  ",
                " /|   |\\ ",
                "(_|___|_)",
            ]
            .iter()
            .enumerate()
            {
                self.centered(x, y + (h - 5) / 2 + i, w, s, PAPER, true);
            }
        }
        self.region(x, y, w, h, Hit::Cat);
    }

    pub fn pixels(&mut self, x: usize, y: usize, sprite: &Sprite) {
        let opaque = |c| if c == 0 { NIGHT } else { c };
        let (pairs, rest) = sprite.0.as_chunks::<2>();
        debug_assert!(rest.is_empty());
        for (row, pair) in self.rows.iter_mut().skip(y).zip(pairs) {
            for (cell, (&top, &bottom)) in row.iter_mut().skip(x).zip(pair[0].iter().zip(&pair[1]))
            {
                cell.fg = opaque(top);
                cell.bg = opaque(bottom);
                cell.ch = if cell.fg == cell.bg {
                    " ".into()
                } else {
                    "▀".into()
                };
            }
        }
    }
    pub fn plain(&self) -> String {
        self.rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|c| c.ch.as_str())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
    pub fn position_cursor(&mut self, x: usize, y: usize) {
        self.cursor = Some((min(x, self.w - 1), min(y, self.h - 1)));
    }
}
fn term_color(c: Rgb, true_color: bool) -> Color {
    let (r, g, b) = ((c >> 16) as u8, (c >> 8) as u8, c as u8);
    if true_color {
        return Color::Rgb { r, g, b };
    }
    let cube = |v: u8| {
        if v < 48 {
            0
        } else if v < 115 {
            1
        } else {
            (v - 35) / 40
        }
    };
    let idx = 16 + 36 * cube(r) + 6 * cube(g) + cube(b);
    let gray = (u16::from(r) + u16::from(g) + u16::from(b)) / 3;
    let neutral = r.max(g).max(b) - r.min(g).min(b) < 32;
    if neutral && gray < 240 {
        Color::AnsiValue(232 + (gray.saturating_sub(3) / 10).min(23) as u8)
    } else {
        Color::AnsiValue(idx)
    }
}

pub fn render(
    out: &mut impl Write,
    frame: &Frame,
    prev: Option<&Frame>,
    true_color: bool,
) -> io::Result<()> {
    let old = prev.filter(|p| {
        p.w == frame.w
            && p.h == frame.h
            && p.mono == frame.mono
            && p.picture.as_ref().map(|p| &p.region) == frame.picture.as_ref().map(|p| &p.region)
    });
    if old.is_some_and(|p| {
        p.rows == frame.rows && p.cursor == frame.cursor && p.picture == frame.picture
    }) {
        return Ok(());
    }
    if frame.picture.is_some() {
        queue!(out, BeginSynchronizedUpdate)?;
    }
    queue!(out, Hide)?;
    if old.is_none() {
        queue!(out, Clear(ClearType::All))?;
    }
    let mut last = None;
    for (y, row) in frame.rows.iter().enumerate() {
        if old.is_some_and(|p| p.rows[y] == *row) {
            continue;
        }
        let span = match (&frame.picture, old) {
            (Some(pic), Some(prev)) => pic.text_span(frame, prev, y),
            _ => 0..frame.w,
        };
        queue!(out, MoveTo(span.start as u16, y as u16))?;
        let mut run = String::new();
        for c in &row[span] {
            if c.ch.is_empty() {
                continue;
            }
            let key = (c.fg, c.bg, c.bold);
            if last != Some(key) {
                if !run.is_empty() {
                    queue!(out, Print(&run))?;
                    run.clear();
                }
                if last.is_none_or(|(_, _, b)| b != c.bold) {
                    queue!(
                        out,
                        SetAttribute(if c.bold {
                            Attribute::Bold
                        } else {
                            Attribute::NormalIntensity
                        })
                    )?;
                }
                if !frame.mono {
                    if last.is_none_or(|(fg, _, _)| fg != c.fg) {
                        queue!(out, SetForegroundColor(term_color(c.fg, true_color)))?;
                    }
                    if last.is_none_or(|(_, bg, _)| bg != c.bg) {
                        queue!(out, SetBackgroundColor(term_color(c.bg, true_color)))?;
                    }
                }
                last = Some(key);
            }
            run.push_str(&c.ch);
        }
        if !run.is_empty() {
            queue!(out, Print(&run))?;
        }
    }
    if let Some(picture) = &frame.picture {
        picture.paint(out, frame, old)?;
    }
    if let Some((x, y)) = frame.cursor {
        queue!(out, MoveTo(x as u16, y as u16), Show)?;
    }
    if frame.picture.is_some() {
        queue!(out, EndSynchronizedUpdate)?;
    }
    out.flush()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn los_paneles_respetan_palabras_y_grupos_de_caracteres() {
        assert_eq!(
            wrap_prose("Consulta los sitios", 13),
            ["Consulta los", "sitios"]
        );
        assert_eq!(
            wrap_prose("neo  web\n\nuna frase", 9),
            ["neo  web", "", "una frase"]
        );
        assert_eq!(wrap_prose("áb猫cd", 2), ["áb", "猫", "cd"]);
        assert_eq!(wrap("uno dos", 5), ["uno d", "os"]);
    }
    #[test]
    fn ancho_y_repintado() {
        assert_eq!(width("áe\u{301}🐈猫"), 6);
        assert_eq!(wrap("uno\n猫a", 2), ["un", "o", "猫", "a"]);
        let mut f = Frame::new(80, 24, false);
        let mut data = Vec::new();
        render(&mut data, &f, Some(&f), true).unwrap();
        assert!(data.is_empty());
        let prev = f.clone();
        f.text(0, 5, "hola", PAPER, false);
        render(&mut data, &f, Some(&prev), true).unwrap();
        assert!(data.len() < 250);
    }
}
