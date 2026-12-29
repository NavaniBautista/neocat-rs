//! Animate the ears from their roots and the head from the neck. Eye and
//! whisker motion are independent. The bottom of the portrait stays planted.
use super::{
    Sprite,
    portrait::{self, DETAIL, INK, SHINE},
};
use crate::agent::Mood;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Lid {
    Open,
    Lowered,
    Closed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Pose {
    lid: Lid,
    gaze: (i32, i32),
    tilt: i32,
    nod: i32,
    ears: (i32, i32),
    breath: i32,
    whiskers: i32,
}

impl Pose {
    pub(super) fn at(mood: Mood, tick: u64) -> Self {
        use Mood::*;
        let t = tick % 80;
        // Lift into a stroke, hold briefly and return to the sitting pose.
        // The pet interaction lasts 1.5 seconds (12 ticks).
        let purr = [3, 5, 7, 9, 10, 10, 10, 9, 8, 6, 4, 2][(t % 12) as usize];
        let lid = match (mood, t) {
            (Sleep | Pet, _) | (Happy, 1..=5) => Lid::Closed,
            (Happy, 0 | 6) | (Error, 0..=3) => Lid::Lowered,
            (_, 19 | 55..=56) => Lid::Closed,
            (_, 20 | 54 | 57) => Lid::Lowered,
            _ => Lid::Open,
        };
        let gaze = match mood {
            Read => ([-1, 0, 1][(t / 3 % 3) as usize], 1),
            Type | Test | Transcribe => (if t % 16 < 9 { 0 } else { 1 }, 1),
            Think => (if t % 24 < 16 { -1 } else { 1 }, -1),
            Listen | Ask => (1, 0),
            Error => (-1, 1),
            Idle if (9..=14).contains(&t) => (1, 0),
            Idle if (36..=44).contains(&t) => (-1, -1),
            _ => (0, 0),
        };
        let (tilt, nod) = match mood {
            Sleep => (7, 4),
            Pet => (-purr, -(purr / 4)),
            Read => (6, 2),
            Type | Transcribe => (3, 2),
            Test => (4, 1),
            Think => (-5, -1),
            Listen => (-3, -1),
            Ask => (-8, 0),
            Error => (4, 3),
            Happy => (-4, if (1..=4).contains(&t) { -2 } else { 0 }),
            Idle => (0, 0),
        };
        let ears = match mood {
            Pet => (-3 * purr, 2 * purr),
            Sleep => (-21, 12),
            Error => (-40, 22),
            Listen => (if t % 24 < 3 { 21 } else { 8 }, -12),
            Ask => (12, 7),
            _ => match t {
                6 | 8 => (-9, 0),
                7 => (-24, 0),
                33 | 35 => (0, 9),
                34 => (0, 21),
                63 => (-16, 0),
                _ => (0, 0),
            },
        };
        let breath = match tick % if mood == Sleep { 40 } else { 32 } {
            5..=8 | 19..=23 => 1,
            9..=18 => 2,
            _ => 0,
        };
        let whiskers = if mood == Pet {
            [0, -3, -2, 1][(t % 4) as usize]
        } else if mood != Sleep && matches!(t, 11 | 12 | 42..=44) {
            -2
        } else {
            0
        };
        Self {
            lid,
            gaze,
            tilt,
            nod,
            ears,
            breath,
            whiskers,
        }
    }

    pub(super) fn changes_eyes(&self) -> bool {
        self.lid != Lid::Open || self.gaze != (0, 0)
    }

    /// Keep the chest anchored. Resolve the motion in the texture's own
    /// coordinates so an ear can twitch less than one original pixel.
    pub(super) fn move_parts(&self, dots: &mut [u8]) {
        let head_moves = self.tilt != 0 || self.nod != 0;
        if !head_moves && self.ears == (0, 0) && self.whiskers == 0 && self.breath == 0 {
            return;
        }
        const S: i32 = (DETAIL / super::SIDE) as i32;
        let source = dots.to_vec();
        let round = |v: i32| (v + v.signum() * 50) / 100;
        for (y, row) in dots.as_chunks_mut::<DETAIL>().0.iter_mut().enumerate() {
            let v = y as i32;
            let ear = v < 24 * S && self.ears != (0, 0);
            let whiskers = (49 * S..79 * S).contains(&v) && self.whiskers != 0;
            let chest = (15 * S - (83 * S - v).abs()).max(0) * self.breath;
            if !(head_moves && v < 85 * S || ear || whiskers || chest > 0) {
                continue;
            }
            let head = (85 * S - v).clamp(0, 20 * S);
            let shift = (65 * S - v) * self.tilt * head / (20 * S);
            for (x, pixel) in row.iter_mut().enumerate() {
                let u = x as i32;
                let mut dx = shift;
                let mut dy = ((u - 55 * S) * self.tilt + self.nod * 100 * S) * head / (20 * S);
                if ear {
                    let near = u < 60 * S;
                    let turn = if near { self.ears.0 } else { self.ears.1 };
                    dx += (24 * S - v) * turn;
                    if turn < 0 && near || turn > 0 && !near {
                        dy += (24 * S - v) * turn.abs() / 2;
                    }
                }
                if whiskers && u > 83 * S {
                    dy += (u - 83 * S) * self.whiskers * 7;
                }
                if chest > 0 && (42 * S..80 * S).contains(&u) {
                    dx += chest * (u - 42 * S).min(25 * S) / (4 * S);
                    dy -= chest * 3;
                }
                let (sx, sy) = ((u - round(dx)) as usize, (v - round(dy)) as usize);
                *pixel = if sx < DETAIL && sy < DETAIL {
                    source[sy * DETAIL + sx]
                } else {
                    0
                };
            }
        }
    }

    pub(super) fn eyes(&self, frame: &mut Sprite) {
        let mut patch = |x: i32, y: i32, lines: &[&str]| {
            for (dy, line) in lines.iter().enumerate() {
                for (dx, code) in line.bytes().enumerate() {
                    if code != b'.' {
                        frame.dot(x + dx as i32, y + dy as i32, portrait::color(code));
                    }
                }
            }
        };
        match self.lid {
            Lid::Closed => {
                patch(
                    55,
                    36,
                    &[
                        "pppssssppc....",
                        "pssppppppsp...",
                        "sppppcpppppc..",
                        "p#pppcccpppsc.",
                        "cp##pccccc###.",
                        "ccc#########o.",
                        "cccc######ccc.",
                        "pccWcccccccco.",
                        "....WWooppsoo.",
                    ],
                );
                patch(
                    77,
                    37,
                    &[
                        "ccppop", "cWppp.", "Wppppo", "W#pp#o", "W####o", "Wp##co", "pocc..",
                    ],
                );
            }
            Lid::Lowered => {
                patch(
                    55,
                    36,
                    &[
                        "pppssssppc.",
                        "pssppppppsp",
                        "sppppccpppps",
                        "p###########",
                        "cp##y##tyt##",
                    ],
                );
                patch(77, 37, &["ccppop", "cWppp.", "W####o"]);
            }
            Lid::Open if self.gaze != (0, 0) => {
                let (dx, dy) = self.gaze;
                patch(59, 39, &["yyyt", "yyyt", "yyyy", "yyyy"]);
                patch(79, 40, &["yy", "yy", "yy"]);
                for y in 39..=41 {
                    frame.dot(61 + dx, y + dy, INK);
                    if y < 41 {
                        frame.dot(60 + dx, y + dy, INK);
                    }
                    frame.dot(79 + dx.max(0), y + 1 + dy, INK);
                }
                for x in [60, 61, 79, 80] {
                    frame.dot(x, if x < 70 { 38 } else { 39 }, SHINE);
                }
            }
            Lid::Open => {}
        }
    }
}
