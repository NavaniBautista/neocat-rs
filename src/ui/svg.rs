use super::cat::{Rgb, Sprite, W};
use std::{collections::BTreeMap, fmt::Write};

pub fn pixels(sprite: &Sprite) -> String {
    let mut paths = BTreeMap::<Rgb, String>::new();
    for (y, row) in sprite.0.iter().enumerate() {
        let mut x = 0;
        while x < W {
            let c = row[x];
            let start = x;
            while x < W && row[x] == c {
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
/// Face from the compact terminal drawing, for the icon at 16 px.
pub fn icon() -> String {
    let small = super::kitten::compact(crate::agent::Mood::Idle, 0, true);
    let mut face = Sprite::default();
    for y in 0..12 {
        for x in 0..15 {
            face.0[y + 2][x] = small.0[y * 2][(x + 2) * 2];
        }
    }
    format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16' width='64' height='64' shape-rendering='crispEdges' role='img' aria-label='Neo'><rect width='16' height='16' rx='3' fill='#101320'/>{}</svg>",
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
/// A still of the actual terminal buffer. Block characters become exact half-cells.
pub fn terminal(f: &super::screen::Frame, title: &str) -> String {
    let (w, h) = (f.w * 10, f.h * 20);
    let mut shapes = BTreeMap::<Rgb, String>::new();
    let mut labels = String::new();
    let mut rect = |x: usize, y: usize, c: Rgb, dy: usize| {
        if c != super::cat::NIGHT {
            write!(shapes.entry(c).or_default(), "M{x} {y}h10v{dy}h-10z").unwrap();
        }
    };
    for (row, cells) in f.rows.iter().enumerate() {
        let mut i = 0;
        while i < cells.len() {
            let current = &cells[i];
            let (x, y) = (i * 10, row * 20);
            if current.ch == "▀" {
                rect(x, y, current.fg, 10);
                rect(x, y + 10, current.bg, 10);
                i += 1;
                continue;
            }
            let mut value = String::new();
            let mut j = i;
            while j < cells.len() {
                let c = &cells[j];
                if c.fg != current.fg || c.bg != current.bg || c.bold != current.bold || c.ch == "▀"
                {
                    break;
                }
                rect(j * 10, y, c.bg, 20);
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
