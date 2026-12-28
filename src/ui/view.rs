use super::{
    app::{App, Kind, MODELS, Overlay},
    cat::{self, GOLD, MINT, NIGHT, PAPER, PEACH, PINK, Rgb},
    screen::{self, EDGE, FIELD, Frame, Hit, LILAC, SOFT, SUB, TEXT, fit, width, wrap},
};
use crate::{
    agent::{Mode, Mood},
    config::Motor,
    model,
};
use unicode_segmentation::UnicodeSegmentation;

pub fn accent(m: Mood) -> Rgb {
    match m {
        Mood::Pet | Mood::Error => PINK,
        Mood::Happy | Mood::Test | Mood::Listen | Mood::Transcribe => MINT,
        Mood::Think | Mood::Read => LILAC,
        Mood::Ask => GOLD,
        Mood::Sleep => SUB,
        _ => PEACH,
    }
}
fn header(f: &mut Frame, a: &App) {
    let w = f.w;
    let y = usize::from(f.h >= 30);
    let x = if w < 58 { 1 } else { 3 };
    if a.show_cat && (f.h < 16 || w < 66 && (!a.log.is_empty() || a.busy() || a.panel.is_some())) {
        f.button(x, y, cat::tiny(a.mood), accent(a.mood), Hit::Cat);
    } else {
        f.button(x, y, "NeoCat", PEACH, Hit::Cat);
    }
    let remote = a.cfg.modelo.motor.remote();
    let name = if a.demo {
        "Ensayo".to_owned()
    } else if remote {
        "NVIDIA · nube".to_owned()
    } else if w > 63 {
        format!("{} · local", fit(a.cfg.model_name(), 20))
    } else {
        "Local".into()
    };
    let label = if !a.demo && w > 39 {
        format!("● {name}  F2")
    } else {
        format!("● {name}")
    };
    let left = w.saturating_sub(width(&label) + x);
    if left > x + 10 {
        let mut available = left - x - 10;
        if !a.demo && !remote && a.cfg.gentleman.automatico {
            let (status, color) = if a.cfg.gentleman.engram && a.journal.notebook.pending {
                ("Engram pendiente", GOLD)
            } else {
                ("Seguimiento", LILAC)
            };
            if available >= width(status) + 12 {
                let start = left - width(status) - 3;
                f.button(start, y, status, color, Hit::Tracking);
                available = start - x - 11;
            }
        }
        let project = fit(&a.project.name, available);
        f.text(x + 7, y, "/", SOFT, false);
        f.text(x + 9, y, &project, TEXT, false);
    }
    f.button(
        left,
        y,
        &label,
        if remote { PINK } else { MINT },
        Hit::Model,
    );
    if f.h > 13 {
        f.text(0, y + 1, &"─".repeat(w), EDGE, false);
    }
}

fn auto_button(f: &mut Frame, a: &App, x: usize, y: usize, space: usize) {
    if !a.show_auto_button() {
        return;
    }
    let active = a.auto_active();
    let label = match (active, space >= 16) {
        (true, true) => " F8 Auto activo ",
        (false, true) => " F8 Automático ",
        (true, false) => "F8 Auto ✓",
        (false, false) => "F8 Auto",
    };
    let (bg, fg) = if active {
        (MINT, NIGHT)
    } else {
        (FIELD, LILAC)
    };
    f.bg(x, y, width(label), 1, bg);
    f.button(x, y, label, fg, Hit::Auto);
}

fn stars(f: &mut Frame, cx: usize, cy: usize) {
    for (dx, dy, mark, color) in [
        (-30, -3, "·", 0x697895),
        (-26, 3, "✦", 0xf8b38c),
        (26, -5, "✧", 0x9e91d9),
        (32, 2, "·", 0x7cbfcb),
        (-36, 5, "·", 0x697895),
        (23, 6, "·", 0x7384aa),
    ] {
        if let (Some(x), Some(y)) = (cx.checked_add_signed(dx), cy.checked_add_signed(dy))
            && y >= 2
            && y + 5 < f.h
        {
            f.text(x, y, mark, color, false);
        }
    }
}

fn intro(f: &mut Frame, a: &App, top: usize, bottom: usize) {
    let (w, h) = (f.w, bottom - top);
    let m = a.mood;
    let sprite = cat::draw(m, a.tick, a.cfg.ui.reduced_motion);
    let title = if a.demo {
        "Practica con Neo"
    } else if a.mood == Mood::Pet {
        "Prrrr…"
    } else if a.mood == Mood::Sleep {
        "Zzz…"
    } else {
        "Hola, soy Neo."
    };
    let subtitle = if a.demo && a.auto_active() {
        "Ensayo con permisos automáticos."
    } else if a.demo {
        "Ensayo sin modelo ni archivos reales."
    } else if !a.message.is_empty() {
        a.message.as_str()
    } else if a.auto_active() {
        "F8 vuelve al modo manual."
    } else {
        "¿Qué programamos hoy?"
    };
    if a.show_cat && w >= 76 && h >= 18 {
        let left = (w - if w >= 85 && !a.demo && !f.mono {
            79
        } else {
            72
        }) / 2;
        let y = top + (h - 18) / 2;
        f.cat(left, y, &sprite, false, m);
        let x = left + 44;
        let mid = y + 8;
        if a.demo {
            f.text(x, mid - 4, "MODO DE PRÁCTICA", PEACH, true);
        } else if !f.mono && x + super::brand::WIDTH + 2 <= w {
            f.pixels(
                x,
                mid - 7,
                &super::brand::wordmark(),
                (super::brand::WIDTH, super::brand::HEIGHT.div_ceil(2)),
                1,
            );
        } else {
            f.text(x, mid - 4, "N E O C A T", PEACH, true);
        }
        f.text(x, mid - 1, title, PAPER, true);
        f.text(x, mid, &fit(subtitle, w - x - 1), TEXT, false);
        if !a.demo {
            f.button(x, mid + 2, "F9", MINT, Hit::Voice);
            f.text(x + 5, mid + 2, "Dictar una tarea", SUB, false);
            f.button(x, mid + 4, "/", MINT, Hit::Commands);
            f.text(x + 5, mid + 4, "Ver comandos", SUB, false);
            f.button(x, mid + 6, "F1", MINT, Hit::Help);
            f.text(x + 5, mid + 6, "Consultar atajos", SUB, false);
        } else {
            f.text(x, mid + 2, "Escribe una tarea y pulsa Enter.", MINT, false);
            if a.auto_active() {
                f.text(x, mid + 4, "F8 vuelve al modo manual.", SUB, false);
            } else {
                f.text(x, mid + 4, "Practica aceptar o rechazar", SUB, false);
                f.text(x, mid + 5, "un cambio ficticio.", SUB, false);
            }
        }
    } else {
        let cat_h = if !a.show_cat {
            0
        } else if w >= 41 && h >= 21 {
            18
        } else if w >= 21 && h >= 12 {
            9
        } else {
            0
        };
        let y = top + h.saturating_sub(cat_h + 3) / 2;
        if cat_h > 0 {
            stars(f, w / 2, y + cat_h / 2);
            let compact = super::kitten::compact(m, a.tick, a.cfg.ui.reduced_motion);
            f.cat(
                (w - if cat_h == 18 { 41 } else { 21 }) / 2,
                y,
                if cat_h == 9 { &compact } else { &sprite },
                cat_h == 9,
                m,
            );
        }
        let at = y + cat_h;
        if at < bottom {
            f.centered(0, at, w, title, PAPER, true);
        }
        if at + 1 < bottom {
            f.centered(0, at + 1, w, subtitle, SUB, false);
        }
        if at + 3 < bottom && !a.demo {
            f.centered(0, at + 3, w, "F9 dictar  ·  / comandos", MINT, false);
        }
    }
}

#[derive(Clone)]
struct Line {
    body: String,
    color: Rgb,
    bold: bool,
}
impl Line {
    fn new(s: &str, color: Rgb, bold: bool) -> Self {
        Self {
            body: s.into(),
            color,
            bold,
        }
    }
}
fn lines(text: &str, w: usize, kind: Kind, prose: bool) -> Vec<Line> {
    let mut current = Vec::new();
    let mut code = false;
    for raw in text.split('\n') {
        let fence = raw.trim_start().starts_with("\u{60}\u{60}\u{60}");
        if fence {
            code = !code;
        }
        let strong = raw.starts_with("# ") || raw.starts_with("## ");
        let fg = if kind == Kind::Error {
            PINK
        } else if kind == Kind::Tool || fence {
            SOFT
        } else if kind == Kind::Note {
            SUB
        } else if raw.starts_with('+') {
            MINT
        } else if raw.starts_with('-') && !raw.starts_with("- ") {
            PINK
        } else if raw.starts_with("@@") {
            LILAC
        } else if code {
            GOLD
        } else if strong || kind == Kind::User {
            PAPER
        } else {
            TEXT
        };
        let wrap_line =
            if prose && !code && !fence && !raw.starts_with([' ', '+', '-', '$', '@', '|']) {
                screen::wrap_prose
            } else {
                wrap
            };
        for row in wrap_line(raw, w) {
            current.push(Line::new(&row, fg, strong));
        }
    }
    current
}
struct Area {
    x: usize,
    y: usize,
    w: usize,
    h: usize,
}
fn put_lines(f: &mut Frame, a: &App, r: Area, lines: &[Line], from_top: bool) {
    f.scroll_max = lines.len().saturating_sub(r.h);
    let scroll = a.scroll.min(f.scroll_max);
    let start = if from_top {
        scroll
    } else {
        f.scroll_max - scroll
    };
    for (i, l) in lines.iter().skip(start).take(r.h).enumerate() {
        f.text(r.x, r.y + i, &fit(&l.body, r.w), l.color, l.bold);
    }
    if f.scroll_max > 0 && r.h > 0 {
        let thumb = ((r.h * r.h) / lines.len()).max(1);
        let off = start * (r.h - thumb) / f.scroll_max;
        for i in 0..r.h {
            f.text(
                f.w - 1,
                r.y + i,
                "│",
                if (off..off + thumb).contains(&i) {
                    SUB
                } else {
                    EDGE
                },
                false,
            );
        }
    }
}

fn companion(f: &mut Frame, a: &App, top: usize, bottom: usize) -> usize {
    let h = bottom - top;
    if !a.show_cat {
        return 1;
    }
    let large = f.w >= 94 && h >= 19;
    let small = !large && f.w >= 66 && h >= 11;
    if !large && !small {
        return 1;
    }
    let (width, height, margin) = if large { (43, 18, 1) } else { (25, 9, 2) };
    let y = top + h.saturating_sub(height + 3) / 2;
    f.cat(
        margin,
        y,
        &if small {
            super::kitten::compact(a.mood, a.tick, a.cfg.ui.reduced_motion)
        } else {
            cat::draw(a.mood, a.tick, a.cfg.ui.reduced_motion)
        },
        small,
        a.mood,
    );
    f.centered(0, y + height, width, a.mood.name(), accent(a.mood), true);
    if y + height + 1 < bottom && !a.message.is_empty() {
        f.centered(1, y + height + 1, width - 2, &a.message, SUB, false);
    }
    for row in top..bottom {
        f.text(width, row, "│", EDGE, false);
    }
    width + 3
}
fn transcript(f: &mut Frame, a: &App, top: usize, bottom: usize) {
    if a.log.is_empty() && !a.busy() && a.panel.is_none() {
        intro(f, a, top, bottom);
        return;
    }
    let x = companion(f, a, top, bottom);
    let w = f.w - x - 2;
    let mut content = Vec::new();
    let mut last_tool = false;
    for entry in a.log.iter().rev().take(140).rev() {
        let label = match entry.kind {
            Kind::User => Some(("Tú", LILAC)),
            Kind::Cat => Some(("Neo", PEACH)),
            Kind::Error => Some(("Neo · atención", PINK)),
            Kind::Preview => Some(("Vista previa · Auto", MINT)),
            Kind::Note | Kind::Tool => None,
        };
        if !content.is_empty() && !(last_tool && entry.kind == Kind::Tool) {
            content.push(Line::new("", TEXT, false));
        }
        if let Some((s, fg)) = label {
            content.push(Line::new(s, fg, true));
        }
        if entry.kind == Kind::Tool {
            content.push(Line::new(
                &format!("↳ {}", entry.text.replace('\n', " ")),
                SUB,
                false,
            ));
        } else {
            content.extend(lines(&entry.text, w, entry.kind, entry.kind == Kind::Cat));
        }
        last_tool = entry.kind == Kind::Tool;
    }
    if !a.streaming.is_empty() {
        content.push(Line::new("", TEXT, false));
        content.push(Line::new("Neo", PEACH, true));
        content.extend(lines(&a.streaming, w, Kind::Cat, true));
    }
    if a.busy() && a.streaming.is_empty() {
        content.push(Line::new("", TEXT, false));
        let lead = if a.cfg.ui.reduced_motion {
            "·"
        } else {
            ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][(a.tick % 10) as usize]
        };
        content.push(Line::new(
            &format!("{lead} {} · {} s", a.mood.name(), a.elapsed),
            accent(a.mood),
            true,
        ));
        if !a.message.is_empty() {
            content.push(Line::new(&a.message, SUB, false));
        }
        if !a.partial.is_empty() {
            content.extend(lines(&a.partial, w, Kind::Note, true));
        }
    }
    put_lines(
        f,
        a,
        Area {
            x,
            y: top,
            w,
            h: bottom - top,
        },
        &content,
        false,
    );
}
fn overlay(f: &mut Frame, a: &App, overlay: &Overlay, top: usize) {
    let h = f.h;
    let w = f.w;
    let consent = matches!(overlay, Overlay::Consent(_));
    let auto = matches!(overlay, Overlay::Auto { .. });
    let x = if (consent || auto) && w >= 80 {
        companion(f, a, top, h - 3)
    } else if w > 64 {
        4
    } else {
        1
    };
    let span = w - x - 2;
    let mut content = Vec::new();
    if let Overlay::Models { index } = overlay {
        f.text(x, top, "Elegir modelo", PAPER, true);
        let tight = h < 18;
        let start = top + if tight { 1 } else { 2 };
        let step = if tight { 1 } else { 3 };
        for (i, &model) in MODELS.iter().enumerate() {
            let y = start + step * i;
            let selected = i == *index;
            let name = match model {
                Motor::Auto => "Automático · local",
                Motor::Gguf => "GGUF directo",
                Motor::Servidor => "Servidor local",
                Motor::Nvidia => "NVIDIA · nube",
            };
            let hint = match model {
                Motor::Auto => "Primero el servidor. Si no responde, uso el GGUF.",
                Motor::Gguf => "Abre Qwen con llama-completion, sin servidor.",
                Motor::Servidor => a.cfg.modelo.url.as_str(),
                Motor::Nvidia if model::credential(&a.cfg) == model::Credential::Missing => {
                    "Falta el token de la pasarela local."
                }
                Motor::Nvidia => "Pediré permiso antes de compartir datos.",
            };
            if selected {
                f.bg(x, y, span, if tight { 1 } else { 2 }, FIELD);
            }
            let marker = if selected { "›" } else { " " };
            let current = if model == a.cfg.modelo.motor {
                "  ✓"
            } else {
                ""
            };
            f.text(
                x,
                y,
                &fit(&format!("{marker} {name}{current}"), span),
                if selected { MINT } else { TEXT },
                selected,
            );
            if !tight {
                f.text(x + 2, y + 1, &fit(hint, span - 2), SUB, false);
            }
            f.region(x, y, span, if tight { 1 } else { 2 }, Hit::Select(i));
        }
        f.text(
            x,
            h - 2,
            &fit("↑ ↓ elegir  ·  Enter usar", span),
            MINT,
            true,
        );
    } else {
        let (title, body) = match overlay {
            Overlay::Consent(req) => (req.title.as_str(), req.detail.as_str()),
            Overlay::Auto { body, .. } => (
                if span >= 28 {
                    "Automático para esta sesión"
                } else {
                    "Auto en esta sesión"
                },
                body.as_str(),
            ),
            Overlay::Text { title, body } => (title.as_str(), body.as_str()),
            _ => unreachable!(),
        };
        f.text(
            x,
            top,
            &fit(title, span),
            if consent || auto { GOLD } else { PEACH },
            true,
        );
        if x == 1 && consent && w >= 46 && width(title) + 14 < w {
            f.text(w - 12, top, "=^･ω･^=", GOLD, true);
        }
        let start = top + if h > 15 { 2 } else { 1 };
        let visible = h - start - 3 - usize::from(auto);
        content.extend(lines(body, span, Kind::Cat, !consent));
        put_lines(
            f,
            a,
            Area {
                x,
                y: start,
                w: span,
                h: visible,
            },
            &content,
            true,
        );
        if f.scroll_max > 0 {
            let limit = (a.scroll + visible).min(content.len());
            f.text(
                x,
                start + visible,
                &fit(&format!("↑ ↓  ·  {limit} / {} líneas", content.len()), span),
                SUB,
                false,
            );
        }
        if auto {
            let activate = if matches!(
                overlay,
                Overlay::Auto {
                    waiting: Some(_),
                    ..
                }
            ) {
                " Ctrl+Y  Activar y aceptar "
            } else {
                " Ctrl+Y  Activar "
            };
            let activate = if width(activate) <= span {
                activate
            } else {
                "Ctrl+Y Aceptar + Auto"
            };
            f.bg(x, h - 3, width(activate), 1, MINT);
            f.button(x, h - 3, activate, NIGHT, Hit::EnableAuto);
            if span >= width(activate) + 14 {
                f.button(
                    x + width(activate) + 3,
                    h - 3,
                    "Esc  Volver",
                    SUB,
                    Hit::Close,
                );
            } else {
                f.button(x, h - 1, "Esc  Volver", SUB, Hit::Close);
            }
            return;
        }
        if consent {
            f.bg(0, h - 2, w, 2, FIELD);
            f.text(
                x,
                h - 2,
                if span >= 25 {
                    "Ctrl+Y  Autorizar una vez"
                } else {
                    "Ctrl+Y  Solo una vez"
                },
                GOLD,
                true,
            );
            let reject = if span < 28 {
                "N  Rechazar"
            } else {
                "N / Esc  Rechazar"
            };
            f.button(x, h - 1, reject, PINK, Hit::Reject);
            let space = if span >= 37 { 16 } else { 9 };
            auto_button(f, a, x + span - space, h - 1, space);
            return;
        }
    }
    f.button(x, h - 1, "Esc  Volver", SUB, Hit::Close);
}
fn editor_rows(a: &App, limit: usize) -> (Vec<String>, usize, usize) {
    let mut lines = vec![String::new()];
    let mut col = 0;
    let mut at = None;
    for (i, g) in a.input.text.grapheme_indices(true) {
        let n = screen::cell_width(g);
        if g != "\n" && col + n > limit {
            col = 0;
            lines.push(String::new());
        }
        if i == a.input.cursor {
            at = Some((col, lines.len() - 1));
        }
        if g == "\n" {
            lines.push(String::new());
            col = 0;
        } else {
            lines.last_mut().unwrap().push_str(g);
            col += n;
        }
    }
    if col == limit && at.is_none() {
        lines.push(String::new());
        col = 0;
    }
    let (x, y) = at.unwrap_or((col, lines.len() - 1));
    (lines, x, y)
}
fn footer(f: &mut Frame, a: &App, top: usize) -> usize {
    let (w, h) = (f.w, f.h);
    let wide = w >= 75;
    let x = if wide { 3 } else { 1 };
    let (rows, cx, cy) = editor_rows(a, w - 2 * x - 4);
    let max_lines = if h >= 24 {
        5
    } else if h >= 14 {
        3
    } else {
        1
    };
    let count = rows.len().min(max_lines);
    let start = cy.saturating_sub(count - 1);
    let pad = usize::from(h >= 15);
    let footer_height = if h >= 30 {
        3
    } else if h >= 25 {
        2
    } else {
        1
    };
    let y = h - count - 2 * pad - footer_height;
    f.bg(x - 1, y, w - 2 * x + 2, count + pad * 2, FIELD);
    f.region(x - 1, y, w - 2 * x + 2, count + pad * 2, Hit::Focus);
    let accent = accent(a.mood);
    for i in y..y + count + pad * 2 {
        f.text(x - 1, i, "▏", accent, true);
    }
    let row = y + pad;
    f.text(x + 1, row, "›", accent, true);
    if rows.len() == 1 && rows[0].is_empty() {
        let hint = if w < 50 && !a.busy() {
            "Escribe tu tarea…"
        } else if a.task.is_some() {
            "Esc para detener"
        } else if a.mood == Mood::Listen {
            "F9 termina · Shift+F9 cancela"
        } else if a.voice.is_some() {
            "Estoy escribiendo el dictado…"
        } else if a.demo {
            "Escribe una tarea de prueba…"
        } else {
            "Escribe una tarea o pulsa / para ver comandos"
        };
        f.text(x + 3, row, &fit(hint, w - x * 2 - 4), SUB, false);
    } else {
        for (i, s) in rows.iter().skip(start).take(count).enumerate() {
            f.text(x + 3, row + i, s, TEXT, false);
        }
    }
    if !a.busy() {
        f.position_cursor(x + 3 + cx, row + cy - start);
    }
    let ybottom = h - if h >= 30 { 2 } else { 1 };
    let mode = if a.mode == Mode::Read || !a.cfg.permisos.edits() {
        "Lectura"
    } else {
        "Editar"
    };
    if a.busy() {
        f.button(x, ybottom, "Esc  Detener", PINK, Hit::Stop);
        if a.auto_active() {
            auto_button(f, a, x + 14, ybottom, if w >= 56 { 16 } else { 9 });
        }
        if a.voice.is_some() && w >= 37 {
            f.button(w - x - 12, ybottom, "F9  Terminar", MINT, Hit::Voice);
            if a.mood == Mood::Listen && w > if a.auto_active() { 80 } else { 56 } {
                let n = usize::from(a.voice_level);
                let meter = if a.cfg.ui.reduced_motion {
                    format!("Voz {n} / 10")
                } else {
                    format!("{}{}", "▰".repeat(n), "▱".repeat(10 - n))
                };
                f.text(w / 2 - 5, ybottom, &meter, MINT, false);
            }
        } else if w > if a.auto_active() { 44 } else { 35 } {
            f.text(
                w - x - 18,
                ybottom,
                &fit(&format!("{} · {}s", a.mood.name(), a.elapsed), 18),
                accent,
                false,
            );
        }
    } else if a.demo {
        if w >= 44 {
            f.button(x, ybottom, "Ctrl+C  Salir", SUB, Hit::Close);
            auto_button(f, a, x + 16, ybottom, if w >= 55 { 16 } else { 9 });
        } else {
            auto_button(f, a, x, ybottom, 9);
        }
        if w >= 36 {
            f.button(w - 15, ybottom, "Enter  Enviar", MINT, Hit::Submit);
        }
    } else if wide {
        f.button(
            x,
            ybottom,
            &format!("^R {mode}"),
            if a.mode == Mode::Read || !a.cfg.permisos.edits() {
                MINT
            } else {
                PEACH
            },
            Hit::Read,
        );
        auto_button(f, a, x + 12, ybottom, 16);
        let full = w >= 87;
        let key = if full { "Ctrl+T" } else { "^T" };
        let think = if a.cfg.modelo.pensar {
            "profundo"
        } else {
            "rápido"
        };
        f.button(x + 30, ybottom, &format!("{key} {think}"), SUB, Hit::Think);
        if full {
            f.button(x + 47, ybottom, "F1 ayuda", SUB, Hit::Help);
        } else {
            f.button(x + 42, ybottom, "F1", SUB, Hit::Help);
        }
        if w >= 102 {
            f.button(
                x + 57,
                ybottom,
                &format!("Web {}", a.web_label()),
                SUB,
                Hit::Web,
            );
        }
        if w >= 117 {
            f.button(
                x + 72,
                ybottom,
                if a.cfg.ui.reduced_motion {
                    "Sin animación"
                } else {
                    "Animación"
                },
                SOFT,
                Hit::Motion,
            );
        }
        let voice = if a.voice_autosend() {
            "F9 auto"
        } else {
            "F9 dictar"
        };
        f.button(w - x - 24, ybottom, voice, SUB, Hit::Voice);
        f.button(w - x - 12, ybottom, "Enter enviar", MINT, Hit::Submit);
    } else {
        let slot = if w >= 53 { 16 } else { 9 };
        auto_button(f, a, x, ybottom, slot);
        let next = if a.show_auto_button() {
            x + slot + 2
        } else {
            x
        };
        f.button(
            next,
            ybottom,
            if w >= 30 { "F9 voz" } else { "F9" },
            SUB,
            Hit::Voice,
        );
        if next + 11 < w - 9 {
            f.button(next + 8, ybottom, "F1", SUB, Hit::Help);
        }
        if next + 19 < w - 9 {
            f.button(next + 12, ybottom, mode, PEACH, Hit::Read);
        }
        f.button(w - 9, ybottom, "Enter ↵", MINT, Hit::Submit);
    }
    let mut boundary = y.saturating_sub(usize::from(h >= 26));
    let options = a.matches();
    if !options.is_empty() {
        let count = (boundary - top).saturating_sub(1).min(options.len()).min(6);
        let offset = a.selected.saturating_sub(count.saturating_sub(1));
        boundary -= count;
        for (i, (cmd, hint)) in options.iter().enumerate().skip(offset).take(count) {
            let y = boundary + i - offset;
            if i == a.selected {
                f.bg(x - 1, y, w - 2 * x + 2, 1, FIELD);
            }
            f.text(
                x + 1,
                y,
                &format!("/{cmd}"),
                if i == a.selected { MINT } else { TEXT },
                i == a.selected,
            );
            if w > 42 {
                f.text(x + 18, y, &fit(hint, w - x * 2 - 20), SUB, false);
            }
            f.region(x, y, w - x * 2, 1, Hit::Select(i));
        }
    }
    boundary
}
pub fn view(a: &App, w: usize, h: usize, mono: bool) -> Frame {
    let mut f = Frame::new(w, h, mono);
    if f.w < 25 || f.h < 10 {
        let w = f.w;
        f.centered(0, 0, w, "=^..^=  Neo", PEACH, true);
        f.centered(0, 2, w, "Amplía a 25 × 10", TEXT, false);
        if a.auto_active() {
            f.centered(0, 3, w, "F8 apaga Auto", MINT, true);
        } else if a.panel.is_some() {
            f.centered(0, 3, w, "Esc para volver", SUB, false);
        }
        return f;
    }
    header(&mut f, a);
    let top = if h >= 27 {
        3
    } else if h >= 14 {
        2
    } else {
        1
    };
    if let Some(panel) = &a.panel {
        overlay(&mut f, a, panel, top);
    } else {
        let bottom = footer(&mut f, a, top);
        if bottom > top {
            transcript(&mut f, a, top, bottom)
        }
    }
    f
}
