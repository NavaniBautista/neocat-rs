use super::cat::{Rgb, Sprite};
use std::{collections::BTreeMap, fmt::Write};

pub fn pixels(sprite: &Sprite) -> String {
    let mut paths = BTreeMap::<Rgb, String>::new();
    for (y, row) in sprite.0.iter().enumerate() {
        let mut x = 0;
        while x < row.len() {
            let c = row[x];
            let start = x;
            while x < row.len() && row[x] == c {
                x += 1;
            }
            let n = x - start;
            if c != 0 {
                write!(paths.entry(c).or_default(), "M{start} {y}h{n}v1h-{n}z").unwrap();
            }
        }
    }
    let mut out = String::new();
    for (rgb, d) in paths {
        writeln!(out, "<path fill='#{rgb:06x}' d='{d}'/>").unwrap();
    }
    out
}
/// Crop the portrait around the face so the eyes stay readable at icon size.
pub fn icon() -> String {
    let face = super::cat::portrait(80, crate::agent::Mood::Idle, 0, true, 0);
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='15 0 64 64' width='64' height='64' shape-rendering='crispEdges' role='img' aria-label='Neo'><rect x='15' width='64' height='64' rx='12' fill='#101320'/>{}</svg>",
        pixels(&face)
    )
}
pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&apos;")
        .replace('"', "&quot;")
}
fn block(s: &str) -> Option<u8> {
    if s.len() != 3 {
        return None;
    }
    let c = s.chars().next()?;
    super::cat::blocks::MASKS
        .iter()
        .find_map(|&(glyph, mask)| (c == glyph).then_some(mask))
}

/// Keep block elements aligned even in an SVG viewer using a different font.
pub fn terminal(f: &super::screen::Frame, title: &str) -> String {
    let (w, h) = (f.w * 10, f.h * 20);
    let mut shapes = BTreeMap::<Rgb, String>::new();
    let mut labels = String::new();
    let mut rect = |x: usize, y: usize, c: Rgb, dx: usize, dy: usize| {
        if c != super::cat::NIGHT {
            write!(shapes.entry(c).or_default(), "M{x} {y}h{dx}v{dy}h-{dx}z").unwrap();
        }
    };
    for (row, cells) in f.rows.iter().enumerate() {
        let mut i = 0;
        while i < cells.len() {
            let current = &cells[i];
            let (x, y) = (i * 10, row * 20);
            if let Some(mask) = block(&current.ch) {
                let dx = if (mask & 0x55) == ((mask >> 1) & 0x55) {
                    10
                } else {
                    5
                };
                for col in (0..10).step_by(dx) {
                    let mut top = 0;
                    let bit = |n| (mask >> (2 * n + col / 5)) & 1;
                    while top < 4 {
                        let mut end = top + 1;
                        while end < 4 && bit(end) == bit(top) {
                            end += 1;
                        }
                        let color = if bit(top) == 0 {
                            current.bg
                        } else {
                            current.fg
                        };
                        rect(x + col, y + top * 5, color, dx, (end - top) * 5);
                        top = end;
                    }
                }
                i += 1;
                continue;
            }
            let mut value = String::new();
            let mut j = i;
            while j < cells.len() {
                let c = &cells[j];
                if c.fg != current.fg
                    || c.bg != current.bg
                    || c.bold != current.bold
                    || block(&c.ch).is_some()
                {
                    break;
                }
                rect(j * 10, y, c.bg, 10, 20);
                value.push_str(&c.ch);
                j += 1;
            }
            let s = value.trim_end();
            if !s.is_empty() {
                let weight = if current.bold { "bold" } else { "normal" };
                writeln!(
                    labels,
                    "<text x='{x}' y='{}' fill='#{:06x}' font-weight='{weight}'>{}</text>",
                    y + 15,
                    current.fg,
                    escape(s)
                )
                .unwrap();
            }
            i = j;
        }
    }
    let mut svg = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' width='{w}' height='{h}' viewBox='0 0 {w} {h}' role='img' aria-label='{}'><rect width='100%' height='100%' fill='#101320'/><g shape-rendering='crispEdges'>",
        escape(title)
    );
    for (color, d) in shapes {
        writeln!(svg, "<path fill='#{color:06x}' d='{d}'/>").unwrap();
    }
    if let Some((x, y)) = f.cursor {
        writeln!(
            svg,
            "<rect x='{}' y='{}' width='2' height='18' fill='#79e4d4'/>",
            x * 10,
            y * 20 + 1
        )
        .unwrap();
    }
    write!(svg,"</g><g font-family='DejaVu Sans Mono,monospace' font-size='16' xml:space='preserve'>{labels}</g></svg>").unwrap();
    svg
}
