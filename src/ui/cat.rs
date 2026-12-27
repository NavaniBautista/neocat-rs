//! Neo is drawn from a single articulated pixel grid. The terminal packs two
//! vertical pixels into a cell. The documentation uses the same frames.
use crate::agent::Mood;
pub type Rgb = u32;
pub const W: usize = 41;
pub const H: usize = 36;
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
const INK: Rgb = 0x382136;
const RIM: Rgb = 0x8f4742;
const BLOOM: Rgb = 0xff9a95;
const FUR: Rgb = 0xffa052;
const LIGHT: Rgb = 0xffca7e;
const SAND: Rgb = 0xf5bc86;
const SHADE: Rgb = 0xea703d;
const STRIPE: Rgb = 0xc65436;
const SEA: Rgb = 0x369f9e;

#[derive(Clone, PartialEq, Eq)]
pub struct Sprite(pub [[Rgb; W]; H]);
impl Default for Sprite {
    fn default() -> Self {
        Self([[0; W]; H])
    }
}
impl Sprite {
    fn dot(&mut self, x: i32, y: i32, c: Rgb) {
        if (x as usize) < W && (y as usize) < H {
            self.0[y as usize][x as usize] = c;
        }
    }
    fn span(&mut self, x: i32, end: i32, y: i32, c: Rgb) {
        for i in x..=end {
            self.dot(i, y, c)
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb) {
        for i in y..y + h {
            self.span(x, x + w - 1, i, c);
        }
    }
    fn band(&mut self, cx: i32, y: i32, half: &[i32], color: Rgb) {
        for (i, &w) in half.iter().enumerate() {
            self.span(cx - w, cx + w, y + i as i32, color);
        }
    }
    fn icon(&mut self, x: i32, y: i32, pattern: &[&str], c: Rgb) {
        for (dy, row) in pattern.iter().enumerate() {
            for (dx, b) in row.bytes().enumerate() {
                if b != b' ' && b != b'.' {
                    self.dot(x + dx as i32, y + dy as i32, c)
                }
            }
        }
    }
    fn star(&mut self, x: i32, y: i32, c: Rgb) {
        self.span(x - 1, x + 1, y, c);
        self.dot(x, y - 1, c);
        self.dot(x, y + 1, c);
    }
    fn outline(&mut self) {
        let prev = self.clone();
        for (y, row) in prev.0.iter().enumerate() {
            for (x, &v) in row.iter().enumerate() {
                if v == 0 {
                    continue;
                }
                for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                    let (u, v) = (x as i32 + dx, y as i32 + dy);
                    if (u as usize) < W && (v as usize) < H && prev.0[v as usize][u as usize] == 0 {
                        self.dot(u, v, if dy < 0 && y < 16 { 0xb35c47 } else { RIM });
                    }
                }
            }
        }
    }
    fn tail(&mut self, t: u64, m: Mood) {
        let swing = if matches!(m, Mood::Sleep | Mood::Ask) {
            0
        } else {
            [0, 0, 1, 1, 1, 0, 0, -1, -1, -1][(t / 2 % 10) as usize]
        };
        self.rect(23, 28, 10, 4, SHADE);
        self.rect(28, 28, 7, 3, FUR);
        self.rect(31, 26, 5, 4, FUR);
        self.rect(32, 24, 5, 4, STRIPE);
        self.rect(33, 21, 5, 5, FUR);
        self.rect(34, 20, 4, 3, LIGHT);
        self.rect(33 + swing, 19, 4, 4, FUR);
        self.rect(32 + swing, 18, 4, 3, PAPER);
        self.rect(33 + swing, 17, 2, 1, PAPER);
        self.rect(34, 23, 4, 1, SHADE);
        self.rect(30, 28, 2, 3, STRIPE);
        self.rect(31, 29, 2, 2, SHADE);
    }
    fn body(&mut self, jump: i32) {
        self.band(
            18,
            19 + jump,
            &[6, 7, 8, 8, 9, 9, 9, 10, 10, 10, 10, 9, 8],
            SHADE,
        );
        self.band(18, 20 + jump, &[6, 7, 8, 8, 8, 9, 9, 9, 9, 8, 7], FUR);
        self.band(18, 21 + jump, &[6, 6, 5, 5, 4, 4, 4, 5, 5, 4, 2], PAPER);
        self.rect(11, 24 + jump, 3, 2, SHADE);
        self.rect(23, 24 + jump, 3, 2, SHADE);
        for x in [12, 23] {
            self.band(x, 28 + jump, &[2, 3, 3, 3, 2], RIM);
            self.band(x, 27 + jump, &[1, 2, 2, 2, 2, 1], PAPER);
            self.rect(x, 31 + jump, 1, 2, SAND);
        }
        // Turquoise kerchief and its bell, always at the same shoulder.
        self.span(11, 25, 22 + jump, SEA);
        self.span(12, 24, 23 + jump, MINT);
        self.span(14, 22, 24 + jump, SEA);
        self.span(16, 20, 25 + jump, MINT);
        self.dot(18, 26 + jump, SEA);
        self.span(23, 26, 24 + jump, MINT);
        self.span(25, 27, 25 + jump, SEA);
        self.rect(17, 24 + jump, 3, 3, INK);
        self.rect(17, 24 + jump, 3, 2, GOLD);
        self.dot(18, 24 + jump, PAPER);
        self.dot(18, 26 + jump, GOLD);
    }
    fn face(&mut self, m: Mood, t: u64, jump: i32) {
        let d = match m {
            Mood::Ask | Mood::Listen => -1,
            Mood::Sleep => 3,
            Mood::Pet => 1,
            _ => 0,
        } + jump;
        let x = match m {
            Mood::Think | Mood::Read => 17,
            Mood::Listen => 19,
            _ => 18,
        };
        // The ears and forehead share the head's origin. Folding both signals a failure.
        let fold = if matches!(m, Mood::Error | Mood::Sleep) {
            4
        } else {
            0
        };
        for side in [-1, 1] {
            let twitch = if m == Mood::Idle && side < 0 && matches!(t % 65, 46 | 47) {
                1
            } else {
                0
            };
            let tip = x + side * (11 + fold / 2);
            for i in 0..10 - fold {
                let y = 3 + i + d + fold + twitch;
                let a = tip + side * (i / 5);
                let b = tip - side * (1 + i);
                self.span(a.min(b), a.max(b), y, if i == 0 { LIGHT } else { FUR });
                if i >= 3 {
                    let a = tip - side;
                    let b = tip - side * (i - 1);
                    self.span(a.min(b), a.max(b), y, if i == 3 { PINK } else { BLOOM });
                }
            }
        }
        self.band(
            x,
            7 + d,
            &[5, 8, 9, 10, 11, 12, 12, 13, 13, 13, 13, 12, 11, 10, 8, 6],
            SHADE,
        );
        self.band(
            x,
            7 + d,
            &[5, 8, 9, 10, 11, 12, 12, 13, 13, 13, 13, 12, 11, 10, 7],
            PEACH,
        );
        self.band(x, 7 + d, &[5, 7, 8, 9, 9, 9, 10, 10, 10, 9], LIGHT);
        self.span(x - 5, x + 4, 7 + d, 0xffdc96);
        self.span(x - 1, x + 1, 7 + d, SHADE);
        self.dot(x, 10 + d, SHADE);
        self.rect(x - 1, 8 + d, 3, 2, SHADE);
        for s in [-1, 1] {
            self.rect(x + 4 * s - 1, 8 + d, 2, 2, SHADE);
            self.dot(x + 4 * s, 10 + d, SHADE);
            self.rect(x + 11 * s - 1, 13 + d, 3, 1, SHADE);
            self.rect(x + 11 * s - 1, 15 + d, 3, 1, SHADE);
            self.rect(x + 9 * s - 1, 17 + d, 3, 1, BLOOM);
            self.dot(x + 10 * s, 16 + d, 0xffb094);
            self.span(x + 13 * s - 1, x + 13 * s + 1, 17 + d, PAPER);
            self.dot(x + 13 * s, 19 + d, PAPER);
        }
        self.band(x, 15 + d, &[1, 3, 4, 6, 8, 8, 7, 5], PAPER);
        self.span(x - 1, x + 1, 17 + d, 0xe65366);
        self.dot(x, 18 + d, INK);
        if matches!(m, Mood::Happy | Mood::Ask | Mood::Listen) {
            self.rect(x - 1, 19 + d, 3, 2, INK);
            if m == Mood::Happy {
                self.span(x - 1, x + 1, 20 + d, PINK)
            }
        } else if m == Mood::Error {
            self.span(x - 1, x + 1, 19 + d, INK);
        } else {
            self.dot(x - 1, 19 + d, INK);
            self.dot(x + 1, 19 + d, INK);
            self.dot(x - 2, 18 + d, INK);
            self.dot(x + 2, 18 + d, INK);
        }
        let blink = matches!(t % 49, 37 | 38) || matches!(m, Mood::Sleep | Mood::Pet | Mood::Happy);
        for s in [-1, 1] {
            let cx = x + 6 * s;
            if blink {
                let y = if m == Mood::Sleep || m == Mood::Idle {
                    15
                } else {
                    14
                };
                self.span(cx - 1, cx + 1, y + d, INK);
                let corner = if y == 15 { 14 } else { 15 };
                self.dot(cx - 2, corner + d, INK);
                self.dot(cx + 2, corner + d, INK);
            } else {
                let offset = if m == Mood::Think {
                    -1
                } else if m == Mood::Listen {
                    1
                } else {
                    0
                };
                let cy = if matches!(m, Mood::Type | Mood::Read | Mood::Test | Mood::Transcribe) {
                    14
                } else {
                    13
                };
                self.rect(cx - 1 + offset, cy + d, 3, 4, INK);
                self.rect(cx - 2 + offset, cy + d + 1, 5, 2, INK);
                self.dot(cx - 1 + offset, cy + d, PAPER);
                self.dot(cx - 1 + offset, cy + 1 + d, PAPER);
                self.dot(cx + 1 + offset, cy + 3 + d, 0x93557a);
            }
        }
        if m == Mood::Error {
            self.rect(x + 7, 17 + d, 2, 2, 0x98dcff);
            self.dot(x + 7, 19 + d, 0x6eacea);
        }
    }
    fn laptop(&mut self, t: u64, mood: Mood) {
        self.rect(9, 23, 20, 10, 0x3f4a75);
        self.rect(10, 23, 18, 9, 0x7386b1);
        self.rect(10, 24, 18, 8, 0x556794);
        self.rect(11, 25, 16, 7, 0x4b5c86);
        if mood == Mood::Transcribe {
            for (i, h) in [1, 3, 5, 3, 1, 3].iter().enumerate() {
                let h = if t / 2 % 2 == 1 { 6 - h } else { *h };
                self.rect(13 + (i as i32) * 2, 28 - h / 2, 1, h, MINT);
            }
        } else if mood == Mood::Test {
            self.icon(16, 26, &["     #", "    # ", "#  #  ", " ##   "], MINT);
        } else {
            self.icon(15, 26, &["#   ", " #  ", "  # ", " #  ", "#   "], MINT);
            self.span(19, 22, 30, PAPER);
        }
        self.span(7, 30, 32, 0xa8b8d6);
        self.span(8, 29, 33, 0x4a557b);
        for (x, flag) in [(8, 0), (29, 1)] {
            let y = if t / 2 % 2 == flag { 27 } else { 29 };
            self.rect(x - 1, y, 3, 2, PAPER);
            self.dot(x, y - 1, PAPER);
            self.dot(x, y + 2, SAND);
        }
    }
    fn book(&mut self) {
        for s in [-1, 1] {
            for k in 0..10 {
                let x = 18 + s * k;
                let y = 26 - k / 4;
                self.rect(x, y, 1, 8, SEA);
                self.rect(x, y, 1, 6, if s < 0 { 0xffddad } else { PAPER });
                if (2..=7).contains(&k) {
                    self.dot(x, y + 2, SAND);
                    self.dot(x, y + 4, SAND);
                }
            }
            self.rect(17 + s * 9, 28, 3, 3, PAPER);
        }
        self.rect(18, 26, 1, 8, 0xcb8f69);
    }
}

pub fn draw(m: Mood, frame: u64, still: bool) -> Sprite {
    let t = if still { 0 } else { frame };
    let jump = if m == Mood::Happy {
        match t {
            1 | 4 => -1,
            2 | 3 => -2,
            _ => 0,
        }
    } else {
        0
    };
    let mut a = Sprite::default();
    a.tail(t, m);
    a.body(jump);
    a.face(m, t, jump);
    match m {
        Mood::Type | Mood::Transcribe | Mood::Test => a.laptop(t, m),
        Mood::Read => a.book(),
        Mood::Ask | Mood::Happy => {
            a.band(6, 20 + jump, &[1, 2, 3, 3, 3, 2, 2, 1], FUR);
            a.band(6, 19 + jump, &[1, 2, 3, 3, 3, 2], PAPER);
            a.rect(5, 22 + jump, 3, 2, BLOOM);
            for (x, y) in [(4, 21), (6, 20), (8, 21)] {
                a.dot(x, y + jump, PINK)
            }
            a.span(6, 10, 25 + jump, PEACH);
        }
        Mood::Think => {
            a.rect(10, 19, 5, 7, SHADE);
            a.band(12, 18, &[1, 2, 2, 2, 2, 2, 1], PAPER);
            a.span(11, 13, 23, SAND);
        }
        _ => {}
    }
    a.outline();
    // Peripheral cues stay separate from Neo's silhouette.
    match m {
        Mood::Pet => {
            let h = &[
                " ## ## ", "#######", "#######", " ##### ", "  ###  ", "   #   ",
            ];
            a.icon(16, 1, h, PINK);
            a.icon(33, 6, h, 0xf65d86);
            a.star(2, 10, PINK);
        }
        Mood::Ask => a.icon(
            33,
            4,
            &[
                " ### ", "#   #", "    #", "   # ", "  #  ", "     ", "  #  ",
            ],
            GOLD,
        ),
        Mood::Error => a.icon(34, 7, &["##", "##", "##", "##", "  ", "##"], PINK),
        Mood::Listen => {
            for i in 0..3 {
                if i == 0 || still || ((t / 2) % 3) >= i {
                    a.icon(33 + i as i32 * 3, 5, &["# ", " #", " #", " #", "# "], MINT);
                }
            }
        }
        Mood::Think => {
            for i in 0..3 {
                if still || t / 3 % 4 >= i {
                    a.rect(30 + 4 * i as i32, 3, 2, 2, GOLD);
                }
            }
        }
        Mood::Sleep => {
            a.icon(
                26,
                0,
                &["#####", "   # ", "  #  ", " #   ", "#####"],
                0x96a1bf,
            );
            a.icon(33, 6, &["###", " # ", "###"], 0x848ba5);
        }
        Mood::Happy => {
            a.star(2, 8, MINT);
            a.star(36, 5, GOLD);
            a.star(18, 2, PAPER);
        }
        _ => {
            a.star(35, 9, MINT);
            a.dot(3, 5, GOLD);
            a.dot(38, 14, 0x8298bb);
        }
    }
    for pixel in &mut a.0[34][6..=34] {
        if *pixel == 0 {
            *pixel = 0x252940;
        }
    }
    a
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reposo_y_movimiento_reducido() {
        for m in [
            Mood::Idle,
            Mood::Type,
            Mood::Test,
            Mood::Read,
            Mood::Think,
            Mood::Sleep,
            Mood::Listen,
            Mood::Ask,
            Mood::Transcribe,
            Mood::Pet,
            Mood::Error,
            Mood::Happy,
        ] {
            assert!(draw(m, 2, true) == draw(m, 37, true));
            assert!(
                draw(m, 1, true)
                    .0
                    .iter()
                    .flatten()
                    .filter(|&&c| c != 0)
                    .count()
                    > 420
            );
        }
        assert!(draw(Mood::Type, 0, false) != draw(Mood::Type, 2, false));
    }
}
