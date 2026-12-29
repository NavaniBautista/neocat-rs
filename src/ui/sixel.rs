//! Windows Terminal uses a virtual 10 × 20 pixel grid per cell. Paint a
//! standard character rendition underneath for hosts that ignore the image.
use super::{
    app::App,
    cat::{PALETTE, Rgb},
    screen::{Frame, Hit, Region},
};
use crossterm::{cursor::MoveTo, queue};
use std::{
    env,
    io::{self, Write},
    ops::Range,
    sync::Arc,
};

const CELL: usize = 10;
const ROW: usize = CELL * 2;
const COLORS: usize = PALETTE.len();

pub(super) fn enabled() -> bool {
    let has = |k: &str| env::var_os(k).is_some_and(|v| !v.is_empty());
    if ["TMUX", "STY", "SSH_TTY", "SSH_CONNECTION"]
        .iter()
        .any(|k| has(k))
    {
        return false;
    }
    if let Ok(value) = env::var("NEO_SIXEL") {
        return value == "1";
    }
    let host = env::var("TERM_PROGRAM").unwrap_or_default();
    let term = env::var("TERM").unwrap_or_default();
    if matches!(term.as_str(), "dumb" | "linux")
        || term.starts_with("screen")
        || term.starts_with("tmux")
    {
        return false;
    }
    if !host.is_empty() {
        return host.eq_ignore_ascii_case("Windows_Terminal");
    }
    // A WSL session launched via wsl.exe may lose the WT_* variables.
    // Exclude other frontends which use a different pixel grid.
    has("WT_SESSION")
        || has("WT_PROFILE_ID")
        || (cfg!(target_os = "linux")
            && (has("WSL_INTEROP") || has("WSL_DISTRO_NAME"))
            && matches!(term.as_str(), "xterm" | "xterm-256color" | "xterm-direct")
            && ![
                "VTE_VERSION",
                "KONSOLE_VERSION",
                "VSCODE_PID",
                "KITTY_WINDOW_ID",
                "WEZTERM_PANE",
                "ALACRITTY_WINDOW_ID",
            ]
            .iter()
            .any(|k| has(k)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Picture {
    pub region: Region,
    dots: Arc<[u8]>,
}

impl Picture {
    pub fn for_frame(f: &Frame, a: &App) -> Option<Self> {
        let region = f.zones.iter().find(|r| r.action == Hit::Cat && r.h > 1)?;
        if f.mono {
            return None;
        }
        debug_assert_eq!(region.w, region.h * 2);
        let image = a.portrait();
        Some(Self {
            region: region.clone(),
            dots: image.resized(region.w * CELL),
        })
    }

    /// Do not erase the image while streaming text alongside it. Only
    /// narrow the span within the cat, where all glyphs are single cells.
    pub fn text_span(&self, f: &Frame, old: &Frame, row: usize) -> Range<usize> {
        let Region { x, y, w, h, .. } = self.region;
        if !(y..y + h).contains(&row) {
            return 0..f.w;
        }
        let (now, was) = (&f.rows[row], &old.rows[row]);
        let changed = || now[x..x + w].iter().zip(&was[x..x + w]);
        let start = if now[..x] == was[..x] {
            x + changed().position(|(a, b)| a != b).unwrap_or(w)
        } else {
            0
        };
        let end = if now[x + w..] == was[x + w..] {
            x + changed().rposition(|(a, b)| a != b).map_or(0, |i| i + 1)
        } else {
            f.w
        };
        start.min(end)..end
    }

    /// Include both the changed image pixels and anything covered up
    /// by the character layer. Round the bounds out to whole cell edges.
    fn dirty(&self, f: &Frame, old: &Frame, row: usize) -> Range<usize> {
        let Region { x, y, w, .. } = self.region;
        let Some(pic) = &old.picture else { return 0..w };
        let span = self.text_span(f, old, y + row);
        let mut start = w;
        let mut end = 0;
        if span.start < x + w && span.end > x && !span.is_empty() {
            start = span.start.saturating_sub(x);
            end = (span.end - x).min(w);
        }
        let stride = w * CELL;
        let offset = row * ROW * stride;
        for top in (offset..offset + ROW * stride).step_by(stride) {
            let a = &self.dots[top..top + stride];
            let b = &pic.dots[top..top + stride];
            if a == b {
                continue;
            }
            if let Some(i) = a.iter().zip(b).position(|(u, v)| u != v) {
                start = start.min(i / CELL);
            }
            if let Some(i) = a.iter().zip(b).rposition(|(u, v)| u != v) {
                end = end.max(i / CELL + 1);
            }
        }
        start.min(end)..end
    }

    pub fn paint(&self, out: &mut impl Write, f: &Frame, prev: Option<&Frame>) -> io::Result<()> {
        let Region { x, y, w, h, .. } = self.region;
        let stride = w * CELL;
        let bands: Vec<_> = (0..h)
            .map(|row| prev.map_or(0..w, |old| self.dirty(f, old, row)))
            .collect();
        let mut row = 0;
        while row < h {
            let mut span = bands[row].clone();
            let start = row;
            row += 1;
            if span.is_empty() {
                continue;
            }
            while row < h && !bands[row].is_empty() {
                span.start = span.start.min(bands[row].start);
                span.end = span.end.max(bands[row].end);
                row += 1;
            }
            queue!(out, MoveTo((x + span.start) as u16, (y + start) as u16))?;
            let lines = &self.dots[start * stride * ROW..row * stride * ROW];
            encode(out, lines, stride, span.start * CELL..span.end * CELL)?;
        }
        Ok(())
    }
}

// A sixel encodes six vertical pixels in one byte. Build only the color
// planes used by a band. Never redefine a slot partway through a picture.
fn encode(out: &mut impl Write, dots: &[u8], stride: usize, span: Range<usize>) -> io::Result<()> {
    let width = span.len();
    write!(out, "\x1bP0;1q\"1;1;{width};{}", dots.len() / stride)?;
    let mut planes = vec![0u8; width * COLORS];
    let mut defined = [false; COLORS];
    for (band, lines) in dots.chunks(6 * stride).enumerate() {
        if band != 0 {
            out.write_all(b"-")?;
        }
        let mut ends = [0; COLORS];
        for (dy, line) in lines.chunks_exact(stride).enumerate() {
            for (x, &color) in line[span.clone()].iter().enumerate() {
                let i = usize::from(color);
                planes[i * width + x] |= 1 << dy;
                ends[i] = ends[i].max(x + 1);
            }
        }
        for (i, end) in ends.into_iter().enumerate() {
            if end == 0 {
                continue;
            }
            write!(out, "$#{i}")?;
            if !defined[i] {
                let color = PALETTE[i];
                let percent = |v: Rgb| ((v & 255) * 100 + 127) / 255;
                write!(
                    out,
                    ";2;{};{};{}",
                    percent(color >> 16),
                    percent(color >> 8),
                    percent(color)
                )?;
                defined[i] = true;
            }
            let plane = &mut planes[i * width..i * width + end];
            let mut start = 0;
            while start < end {
                let value = plane[start];
                let mut stop = start + 1;
                while stop < end && plane[stop] == value {
                    stop += 1;
                }
                let len = stop - start;
                if len >= 4 {
                    write!(out, "!{len}{}", char::from(b'?' + value))?;
                } else {
                    out.write_all(&[b'?' + value; 3][..len])?;
                }
                start = stop;
            }
            plane.fill(0);
        }
    }
    out.write_all(b"\x1b\\")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::screen::{self, TEXT};

    #[test]
    fn solo_se_envian_las_celdas_del_retrato_que_cambian() {
        let mut previous = Frame::new(80, 24, false);
        previous.picture = Some(Picture {
            region: Region {
                x: 2,
                y: 4,
                w: 20,
                h: 10,
                action: Hit::Cat,
            },
            dots: vec![0; 200 * 200].into(),
        });
        let mut chat = previous.clone();
        chat.text(31, 5, "Escribiendo…", TEXT, true);
        let mut out = Vec::new();
        screen::render(&mut out, &chat, Some(&previous), true).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Escribiendo…") && !text.contains("\x1bP"));
        let mut next = chat.clone();
        let dots = &mut next.picture.as_mut().unwrap().dots;
        Arc::make_mut(dots)[24 * 200 + 32] = 2;
        let mut out = Vec::new();
        screen::render(&mut out, &next, Some(&chat), true).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("\x1b[6;6H\x1bP0;1q\"1;1;10;20"));
        assert_eq!(text.matches("\x1bP").count(), 1);
        assert!(text.contains("\x1b\\"));
        let mut out = Vec::new();
        screen::render(&mut out, &next, Some(&next), true).unwrap();
        assert!(out.is_empty());
    }

    #[test]
    fn la_ultima_banda_no_pinta_fuera_de_la_imagen() {
        let mut out = Vec::new();
        encode(&mut out, &[0; 30 * 20], 30, 10..20).unwrap();
        let bytes = String::from_utf8(out).unwrap();
        assert!(bytes.starts_with("\x1bP0;1q\"1;1;10;20"));
        assert!(bytes.ends_with("!10~-$#0!10~-$#0!10~-$#0!10B\x1b\\"));
    }
}
