//! Solid Unicode block elements. Fit the two terminal colors to the image
//! under the glyph instead of picking a single fur color for each half-cell.
use super::{DETAIL, Image, PALETTE, Rgb};

// Two columns by four rows. The inverse of every mask is obtained by
// swapping foreground and background. These glyphs need no special font.
pub(in crate::ui) const MASKS: [(char, u8); 9] = [
    ('▀', 0b0000_1111),
    ('▌', 0b0101_0101),
    ('▘', 0b0000_0101),
    ('▝', 0b0000_1010),
    ('▖', 0b0101_0000),
    ('▗', 0b1010_0000),
    ('▚', 0b1010_0101),
    ('▂', 0b1100_0000),
    ('▆', 0b1111_1100),
];

#[derive(Default, Clone, Copy, PartialEq, Eq)]
struct Color(i32, i32, i32);
impl Color {
    fn add(self, c: Self) -> Self {
        Self(self.0 + c.0, self.1 + c.1, self.2 + c.2)
    }
    fn sub(self, c: Self) -> Self {
        Self(self.0 - c.0, self.1 - c.1, self.2 - c.2)
    }
    fn mean(self, n: i32) -> Self {
        let avg = |v: i32| (v + n / 2) / n;
        Self(avg(self.0), avg(self.1), avg(self.2))
    }
    // Narrow details need extra contrast after area filtering. Sharpen only
    // samples on the cat, keeping the surrounding terminal background flat.
    fn detail(self, around: Self) -> Self {
        if self.rgb() == super::NIGHT {
            return self;
        }
        let lift = |v: i32, sum: i32| (v + ((v * 4 - sum) * 3 / 16).clamp(-45, 45)).clamp(0, 255);
        Self(
            lift(self.0, around.0),
            lift(self.1, around.1),
            lift(self.2, around.2),
        )
    }
    fn rgb(self) -> Rgb {
        ((self.0 as u32) << 16) | ((self.1 as u32) << 8) | self.2 as u32
    }
    fn energy(self) -> i32 {
        self.0 * self.0 * 2 + self.1 * self.1 * 3 + self.2 * self.2
    }
}

fn fit(samples: [Color; 8]) -> (char, Rgb, Rgb) {
    if samples.iter().all(|&c| c == samples[0]) {
        let color = samples[0].rgb();
        return (' ', color, color);
    }
    let sum = samples.iter().copied().fold(Color::default(), Color::add);
    // Maximizing the energy captured by the two means minimizes weighted
    // squared error. Edges, diagonals and catchlights choose different cuts.
    let mut best = -1;
    let mut result = (' ', 0, 0);
    for (glyph, mask) in MASKS {
        let mut fg = Color::default();
        for (i, &c) in samples.iter().enumerate() {
            if mask & (1 << i) != 0 {
                fg = fg.add(c);
            }
        }
        let bg = sum.sub(fg);
        let count = mask.count_ones() as i32;
        let score = fg.energy() / count + bg.energy() / (8 - count);
        if score > best {
            best = score;
            result = (glyph, fg.mean(count).rgb(), bg.mean(8 - count).rgb());
        }
    }
    result
}

impl Image {
    pub(in crate::ui) fn blocks(&self, columns: usize) -> Vec<(char, Rgb, Rgb)> {
        let size = columns * 2;
        let edge = |i: usize| (i * DETAIL + size / 2) / size;
        let mut pixels = vec![Color::default(); size * size];
        for (y, row) in pixels.chunks_exact_mut(size).enumerate() {
            let y0 = edge(y);
            let y1 = edge(y + 1);
            for (x, pixel) in row.iter_mut().enumerate() {
                let x0 = edge(x);
                let x1 = edge(x + 1);
                let mut sum = Color::default();
                let mut amber = 0;
                let mut nose = 0;
                let mut light = 0;
                for j in y0..y1 {
                    for &idx in &self.0[j * DETAIL + x0..j * DETAIL + x1] {
                        let [b, g, r, _] = PALETTE[idx as usize].to_le_bytes();
                        sum = sum.add(Color(r.into(), g.into(), b.into()));
                        amber +=
                            i32::from(g > 130 && g.saturating_sub(b) > 65 && r.abs_diff(g) < 50);
                        nose += i32::from(r.saturating_sub(g) > 105 && g < 95);
                        light += i32::from(r > 236 && g > 238 && b > 230);
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as i32;
                *pixel = if amber * 6 >= n {
                    Color(240, 193, 43)
                } else if nose * 6 >= n {
                    Color(238, 56, 37)
                } else if light * 3 >= n {
                    Color(255, 253, 243)
                } else {
                    sum.mean(n)
                };
            }
        }
        let mut cells = Vec::with_capacity(columns * columns / 2);
        let raw = pixels.clone();
        for y in 1..size - 1 {
            for x in 1..size - 1 {
                let i = y * size + x;
                let neighbors = raw[i - 1]
                    .add(raw[i + 1])
                    .add(raw[i - size])
                    .add(raw[i + size]);
                pixels[i] = raw[i].detail(neighbors);
            }
        }
        for rows in pixels.chunks_exact(size * 4) {
            for x in (0..size).step_by(2) {
                cells.push(fit(std::array::from_fn(|i| {
                    rows[(i / 2) * size + x + i % 2]
                })));
            }
        }
        cells
    }
}
