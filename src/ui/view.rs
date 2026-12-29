use super::{
    app::{App, Kind, Overlay},
    cat::{self, GOLD, MINT, NIGHT, PAPER, PEACH, PINK, Rgb},
    screen::{self, EDGE, FIELD, Frame, Hit, LILAC, SOFT, SUB, TEXT, fit, width, wrap},
};
use crate::{
    agent::{Mode, Mood},
    config::{Internet, LocalMode, Motor},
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
    if a.show_cat
        && !f.zones.iter().any(|r| r.action == Hit::Cat && r.h > 1)
        && (f.h < 16 || w < 66 && (!a.log.is_empty() || a.busy() || a.panel.is_some()))
    {
        f.button(x, y, cat::tiny(a.mood), accent(a.mood), Hit::Cat);
    } else {
        f.button(x, y, "NeoCat", PEACH, Hit::Cat);
    }
    let remote = a.cfg.modelo.motor.remote();
    let paused = !a.demo && a.cfg.modelo.blocked().is_some();
    let local = a.cfg.modelo.display_name();
    let name = if a.demo {
        "Ensayo".to_owned()
    } else if remote {
        "NVIDIA · nube".to_owned()
    } else {
        let suffix = if paused {
            if w < 36 { " pausa" } else { " · en pausa" }
        } else if a.cfg.modelo.hybrid() {
            if w < 40 { " · Auto" } else { " · GPU auto" }
        } else if a.cfg.modelo.cpu_only() {
            " · CPU"
        } else if w > 63 {
            " · local"
        } else {
            ""
        };
        let space =
            w.saturating_sub(2 * x + 7 + width(suffix) + if w > 39 || paused { 6 } else { 2 });
        let short = if space < width(local) {
            local.split_whitespace().next().unwrap_or(local)
        } else {
            local
        };
        format!("{}{suffix}", fit(short, space.min(20)))
    };
    let label = if !a.demo && (w > 39 || paused) {
        format!("● {name}  F2")
    } else {
        format!("● {name}")
    };
    let model_left = w.saturating_sub(width(&label) + x);
    let window = a.cfg.modelo.window();
    let left = if !a.demo && !remote && !paused && window >= 65536 && model_left >= x + 20 {
        let badge = if window.is_multiple_of(1024) {
            format!("{}K", window / 1024)
        } else {
            window.to_string()
        };
        let start = model_left - width(&badge) - 2;
        f.button(start, y, &badge, SUB, Hit::Context);
        start
    } else {
        model_left
    };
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
        model_left,
        y,
        &label,
        if paused {
            GOLD
        } else if remote {
            PINK
        } else {
            MINT
        },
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
    let active = a.auto_active() && !matches!(a.panel, Some(Overlay::Consent(_)));
    let label = match (active, a.edits_only(), space >= 16) {
        (true, true, true) => " F8 Auto editar ",
        (true, true, false) => "F8 Edit ✓",
        (true, false, true) => " F8 Auto activo ",
        (false, _, true) => " F8 Automático ",
        (true, false, false) => "F8 Auto ✓",
        (false, _, false) => "F8 Auto",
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

fn draw_cat(f: &mut Frame, a: &App, x: usize, y: usize, side: usize) {
    let image = (!f.mono).then(|| a.portrait());
    f.cat(x, y, side, image.as_ref(), a.mood);
}

fn intro(f: &mut Frame, a: &App, top: usize, bottom: usize) {
    let (w, h) = (f.w, bottom - top);
    let title = if a.mood == Mood::Pet {
        "Prrrr…"
    } else if a.demo {
        "Practica con Neo"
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
    } else if a.cfg.modelo.blocked().is_some() {
        "F2 para elegir modelo"
    } else if a.edits_only() && w >= 30 {
        "Edición automática · F8 pausa"
    } else if a.auto_active() {
        "F8 vuelve al modo manual."
    } else {
        "¿Qué programamos hoy?"
    };
    if a.show_cat && w >= 76 && h >= 18 {
        let space = if a.demo {
            36
        } else if !f.mono && w >= 80 {
            super::brand::WIDTH
        } else {
            28
        };
        let gap = if w >= 94 { 6 } else { 4 };
        let available = h - usize::from(f.h < 26);
        let side = cat::SIDE.min(2 * available).min(w - space - gap - 4) & !1;
        let left = (w - side - gap - space) / 2;
        let y = top + (h - side / 2) / 2;
        draw_cat(f, a, left, y, side);
        let x = left + side + gap;
        let mid = top + h / 2 - 1;
        if a.demo {
            f.text(x, mid - 4, "MODO DE PRÁCTICA", PEACH, true);
        } else if !f.mono && x + super::brand::WIDTH + 2 <= w {
            f.pixels(x, mid - 7, &super::brand::wordmark());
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
            f.text(x, mid + 6, "F3", MINT, true);
            f.text(x + 5, mid + 6, "Ver a Neo de cerca", SUB, false);
            f.region(x, mid + 6, 23, 1, Hit::Zoom);
        } else {
            f.text(x, mid + 2, "Escribe una tarea y pulsa Enter.", MINT, false);
            if a.auto_active() {
                f.text(x, mid + 4, "F8 vuelve al modo manual.", SUB, false);
            } else {
                f.text(x, mid + 4, "Practica aceptar o rechazar", SUB, false);
                f.text(x, mid + 5, "un cambio ficticio.", SUB, false);
            }
            f.button(x, mid + 7, "F3  Ver a Neo de cerca", MINT, Hit::Zoom);
        }
    } else {
        let mut side = cat::SIDE.min(w).min(2 * h.saturating_sub(3)) & !1;
        if !a.show_cat || side < cat::MIN_SIDE {
            side = 0;
        }
        let cat_h = side / 2;
        let y = top + h.saturating_sub(cat_h + 3) / 2;
        if side > 0 {
            stars(f, w / 2, y + cat_h / 2);
            draw_cat(f, a, (w - side) / 2, y, side);
        }
        let at = y + cat_h + usize::from(cat_h > 0);
        if at < bottom {
            f.centered(0, at, w, title, PAPER, true);
        }
        if at + 1 < bottom {
            f.centered(0, at + 1, w, subtitle, SUB, false);
        }
        if at + 3 < bottom && a.show_cat {
            let label = "F3  Ver a Neo de cerca";
            f.button((w - width(label)) / 2, at + 3, label, MINT, Hit::Zoom);
        }
        if at + 5 < bottom && a.show_cat {
            let label = "Ctrl+P  Acariciar";
            f.button((w - width(label)) / 2, at + 5, label, PINK, Hit::Cat);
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

// Use the spare rows in portrait windows for a full-width picture above
// the conversation. Always leave room to read the last message.
fn stacked(f: &mut Frame, a: &App, top: usize, bottom: usize) -> usize {
    let height = bottom - top;
    if !a.show_cat || f.mono || f.w >= 66 || height < 22 {
        return top;
    }
    let side = f.w.min(2 * (height - 13)).min(height) & !1;
    draw_cat(f, a, (f.w - side) / 2, top, side);
    let label = top + side / 2;
    f.centered(0, label + 1, f.w, a.mood.name(), accent(a.mood), true);
    f.text(0, label + 2, &"─".repeat(f.w), EDGE, false);
    label + 3
}

fn companion(f: &mut Frame, a: &App, top: usize, bottom: usize) -> usize {
    let h = bottom - top;
    if !a.show_cat {
        return 1;
    }
    if f.w < 66 || h < 11 {
        return 1;
    }
    // Leave at least 38 columns for conversation and the permission controls.
    let side = cat::SIDE.min(2 * (h - 3)).min(f.w - 47).min(f.w * 2 / 5) & !1;
    let height = side / 2;
    let width = side + 4;
    let y = top + h.saturating_sub(height + 3) / 2;
    draw_cat(f, a, 2, y, side);
    f.centered(0, y + height, width, a.mood.name(), accent(a.mood), true);
    if y + height + 1 < bottom && !a.message.is_empty() {
        f.centered(1, y + height + 1, width - 2, &a.message, SUB, false);
    }
    for row in top..bottom {
        f.text(width, row, "│", EDGE, false);
    }
    width + 3
}
/// The history stays put while the user types or Neo animates. Keep a
/// single layout per chat, invalidated on append, reload or width change.
pub(super) struct WrappedLog {
    width: usize,
    rows: Vec<Line>,
}

fn wrap_history(a: &App, w: usize) -> WrappedLog {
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
    WrappedLog {
        width: w,
        rows: content,
    }
}

fn transcript(f: &mut Frame, a: &App, top: usize, bottom: usize) {
    if a.log.is_empty() && !a.busy() && a.panel.is_none() {
        intro(f, a, top, bottom);
        return;
    }
    let top = stacked(f, a, top, bottom);
    let x = companion(f, a, top, bottom);
    let w = f.w - x - 2;
    let mut cached = a.wrapped.borrow_mut();
    if cached.as_ref().is_some_and(|log| log.width != w) {
        *cached = None;
    }
    let content = &mut cached.get_or_insert_with(|| wrap_history(a, w)).rows;
    let history_rows = content.len();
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
        content,
        false,
    );
    // The live response and the progress indicator belong to this frame.
    content.truncate(history_rows);
}
fn overlay(f: &mut Frame, a: &App, overlay: &Overlay, top: usize) {
    let h = f.h;
    let w = f.w;
    let consent = matches!(overlay, Overlay::Consent(_));
    let auto = matches!(overlay, Overlay::Auto { .. });
    let top = if (consent || auto) && h >= 40 {
        stacked(f, a, top, h - 4)
    } else {
        top
    };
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
        let local = a.cfg.modelo.modo_local;
        let suffix = match local {
            LocalMode::Pausa => " · pausa",
            LocalMode::Cpu => " · CPU",
            LocalMode::Hibrido if span >= 25 => " · GPU + RAM",
            LocalMode::Hibrido => " · GPU",
            LocalMode::Normal => " · local",
        };
        let local_name = fit(
            a.cfg.modelo.display_name(),
            span.saturating_sub(5 + width(suffix)).min(30),
        );
        let primary = format!("{local_name}{suffix}");
        let cpu = format!("{local_name} · CPU");
        for (i, &model) in a.engines().iter().enumerate() {
            let y = start + step * i;
            let selected = i == *index;
            let blocked = local.blocked(model).is_some();
            let name = match model {
                Motor::Auto => primary.as_str(),
                Motor::Gguf if blocked => "GGUF en pausa",
                Motor::Servidor if blocked => "Servidor en pausa",
                Motor::Gguf if local == LocalMode::Hibrido => &cpu,
                Motor::Gguf if local == LocalMode::Cpu => "GGUF · CPU",
                Motor::Gguf => "GGUF directo",
                Motor::Servidor => "Servidor local",
                Motor::Nvidia => "NVIDIA · nube",
            };
            let hint = match model {
                _ if blocked => "Revisa modelo.modo_local en neo.toml.",
                Motor::Auto if local == LocalMode::Hibrido => "Local. Si falta CUDA, uso la CPU.",
                Motor::Gguf if local == LocalMode::Hibrido => "Local. Solo CPU, hasta dos hilos.",
                Motor::Auto | Motor::Gguf if local == LocalMode::Cpu => {
                    "GGUF sin servidor ni GPU. Puede usar mucha RAM."
                }
                Motor::Auto => "Automático. Primero el servidor y después el GGUF.",
                Motor::Gguf => "Abre el modelo local con llama-completion, sin servidor.",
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
fn editor_rows(
    text: &str,
    cursor: usize,
    limit: usize,
    height: usize,
) -> (Vec<&str>, usize, usize) {
    // Every newline occupies at least one row. Other paragraphs outside the
    // viewport need no grapheme segmentation, even on an animation frame.
    let first = text[..cursor]
        .rmatch_indices('\n')
        .nth(height - 1)
        .map_or(0, |(i, _)| i + 1);
    let mut lines = Vec::with_capacity(height);
    let mut start = first;
    let mut col = 0;
    let mut at = None;
    for (offset, g) in text[first..].grapheme_indices(true) {
        let i = first + offset;
        let n = screen::cell_width(g);
        if g != "\n" && col + n > limit {
            lines.push(&text[start..i]);
            start = i;
            col = 0;
        }
        if i == cursor {
            at = Some((col, lines.len()));
        }
        if g == "\n" {
            lines.push(&text[start..i]);
            start = i + 1;
            col = 0;
        } else {
            col += n;
        }
        if let Some((x, y)) = at
            && lines.len() >= height
            && lines.len() > y
        {
            return (lines, x, y);
        }
    }
    lines.push(&text[start..]);
    if col == limit && at.is_none() {
        lines.push("");
        col = 0;
    }
    let (x, y) = at.unwrap_or((col, lines.len() - 1));
    (lines, x, y)
}
fn footer(f: &mut Frame, a: &App, top: usize) -> usize {
    let (w, h) = (f.w, f.h);
    let wide = w >= 75;
    let x = if wide { 3 } else { 1 };
    let max_lines = if h >= 24 {
        5
    } else if h >= 14 {
        3
    } else {
        1
    };
    let (rows, cx, cy) = editor_rows(&a.input.text, a.input.cursor, w - 2 * x - 4, max_lines);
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
        let hint = if !a.demo && !a.busy() && a.cfg.modelo.blocked().is_some() {
            if a.cfg.web.modo == Internet::Directo {
                "Busca en internet …"
            } else {
                "Pulsa / para ver comandos"
            }
        } else if w < 50 && !a.busy() {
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
    } else if a.cfg.modelo.blocked().is_some() {
        f.button(x, ybottom, "F2 Modelos", MINT, Hit::Model);
        f.button(x + 12, ybottom, "F1 Ayuda", SUB, Hit::Help);
        if w >= 40 {
            f.button(x + 23, ybottom, "F9 Dictar", SUB, Hit::Voice);
        }
        if w >= 55 {
            let action = if a.cfg.web.modo == Internet::Directo {
                "Enter buscar"
            } else {
                "Enter comando"
            };
            f.button(w - x - 13, ybottom, action, SUB, Hit::Submit);
        }
        if w >= 76 && a.cfg.web.modo == Internet::Directo {
            f.button(x + 35, ybottom, "Web directa", MINT, Hit::Web);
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
fn portrait(f: &mut Frame, a: &App) {
    let (w, h) = (f.w, f.h);
    let side = cat::SIDE.min(w).min(2 * (h - 2)) & !1;
    let y = 1 + (h - 2 - side / 2) / 2;
    draw_cat(f, a, (w - side) / 2, y, side);
    let status = if a.edits_only() {
        "F8 Auto editar"
    } else if a.auto_active() {
        "F8 Auto activo"
    } else {
        a.mood.name()
    };
    f.centered(
        0,
        0,
        w,
        status,
        if a.auto_active() {
            MINT
        } else {
            accent(a.mood)
        },
        true,
    );
    let (pet, back) = if w >= 34 {
        ("Ctrl+P  Acariciar", "Esc  Volver")
    } else {
        ("Ctrl+P Mimo", "Esc Volver")
    };
    let gap = if w >= 40 { 6 } else { 3 };
    let x = (w - width(pet) - gap - width(back)) / 2;
    f.button(x, h - 1, pet, PINK, Hit::Cat);
    f.button(x + width(pet) + gap, h - 1, back, MINT, Hit::Close);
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
    if a.portrait_open() {
        portrait(&mut f, a);
        return f;
    }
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
    header(&mut f, a);
    f
}

#[cfg(test)]
mod tests {
    use super::editor_rows;
    use unicode_segmentation::UnicodeSegmentation;

    #[test]
    fn acotar_el_borrador_conserva_el_cursor_y_las_filas_visibles() {
        let text = "uno\ndos\n\ná👩🏽‍💻\n1234567\nfin largo con ñ\n\núltima línea\n";
        for cursor in text
            .grapheme_indices(true)
            .map(|(i, _)| i)
            .chain([text.len()])
        {
            for width in [3, 7, 20] {
                let (all, x, y) = editor_rows(text, cursor, width, 100);
                for height in [1, 3, 5] {
                    let (rows, cx, cy) = editor_rows(text, cursor, width, height);
                    let start = y.saturating_sub(height - 1);
                    let first = cy.saturating_sub(height - 1);
                    assert_eq!((cx, cy - first), (x, y - start));
                    assert!(
                        rows[first..]
                            .iter()
                            .take(height)
                            .eq(all[start..].iter().take(height))
                    );
                }
            }
        }
        let long = "ficha\n".repeat(50_000);
        for cursor in [0, long.len() / 2, long.len()] {
            assert_eq!(editor_rows(&long, cursor, 60, 5).0.len(), 5);
        }
    }
}
