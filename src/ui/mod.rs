pub mod app;
pub mod brand;
pub mod cat;
pub mod editor;
pub mod screen;
mod sixel;
pub mod svg;
pub mod view;
use crate::{
    config::Config,
    store::{Journal, Project, clean},
};
use anyhow::{Context, Result, ensure};
use app::App;
use crossterm::{
    cursor::{Hide, Show},
    event::{
        self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
        EnableFocusChange, EnableMouseCapture, Event, MouseButton, MouseEventKind,
    },
    execute,
    style::{Attribute, Print, ResetColor, SetAttribute},
    terminal::{
        self, DisableLineWrap, EnableLineWrap, EnterAlternateScreen, LeaveAlternateScreen, SetTitle,
    },
};
use std::{
    env,
    io::{self, IsTerminal, Write},
    time::{Duration, Instant},
};
#[cfg(unix)]
use tokio::signal::unix::{SignalKind, signal};

struct Terminal {
    mouse: bool,
}
impl Drop for Terminal {
    fn drop(&mut self) {
        let mut out = io::stdout();
        if self.mouse {
            let _ = execute!(out, DisableMouseCapture);
        }
        let _ = execute!(
            out,
            DisableBracketedPaste,
            DisableFocusChange,
            SetAttribute(Attribute::Reset),
            ResetColor,
            EnableLineWrap,
            Show,
            LeaveAlternateScreen,
            Print("\x1b[23;2t")
        );
        let _ = terminal::disable_raw_mode();
    }
}
fn enter(mouse: bool) -> Result<Terminal> {
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Abre neo en una terminal interactiva o usa neo preguntar \"tu pregunta\"."
    );
    terminal::enable_raw_mode()?;
    let guard = Terminal { mouse };
    let mut stdout = io::stdout();
    execute!(
        stdout,
        Print("\x1b[22;2t"),
        EnterAlternateScreen,
        Hide,
        DisableLineWrap,
        EnableBracketedPaste,
        EnableFocusChange
    )?;
    if mouse {
        execute!(stdout, EnableMouseCapture)?;
    }
    Ok(guard)
}
pub async fn run(cfg: Config, p: Project, demo: bool) -> Result<()> {
    let _guard = enter(!cfg.ui.sin_raton)?;
    let _lease = if demo { None } else { Some(p.lock()?) };
    let mut j = if demo {
        Journal::default()
    } else {
        p.journal()?
    };
    if !demo {
        j.starts = j.starts.saturating_add(1);
        p.persist(&j)?;
        p.update("Disponible", "Esperando una tarea")?;
    }
    let mut a = App::new(p, cfg, j, demo);
    #[cfg(unix)]
    let mut exit = signal(SignalKind::terminate())?;
    #[cfg(unix)]
    let mut hangup = signal(SignalKind::hangup())?;
    #[cfg(unix)]
    let mut interrupted = signal(SignalKind::interrupt())?;
    let mono = env::var_os("NO_COLOR").is_some();
    let graphics = !mono && sixel::enabled();
    let true_color = graphics
        || env::var("COLORTERM").is_ok_and(|s| s == "truecolor" || s == "24bit")
        || env::var("TERM").is_ok_and(|v| v.contains("direct"));
    let mut prev: Option<screen::Frame> = None;
    let mut buf = Vec::new();
    let mut active = true;
    let mut last_status = Instant::now();
    let mut old_mood = None;
    let mut dirty = true;
    let mut old_tick = 0;
    let mut old_time = 0;
    let mut old_size = (0, 0);
    while !a.quit {
        let size = terminal::size()?;
        if last_status.elapsed() >= Duration::from_millis(250) {
            last_status = Instant::now();
            if !demo && a.project.take_stop() && a.busy() {
                a.cancel()?;
                dirty = true;
            }
        }
        if a.busy() {
            let changed = a
                .task
                .as_ref()
                .is_some_and(|r| !r.events.is_empty() || r.events.is_closed())
                || a.voice
                    .as_ref()
                    .is_some_and(|v| !v.events.is_empty() || v.events.is_closed());
            if changed {
                a.drain()?;
                dirty = true;
            }
        }
        a.tick();
        if old_mood != Some(a.mood) {
            execute!(
                io::stdout(),
                SetTitle(format!(
                    "Neo · {} · {}",
                    a.mood.name(),
                    clean(&a.project.name)
                ))
            )?;
            old_mood = Some(a.mood);
            dirty = true;
        }
        if a.announce {
            if a.cfg.ui.campana {
                buf.push(7);
            }
            a.announce = false;
        }
        if prev.is_none()
            || dirty
            || old_size != size
            || old_time != a.elapsed
            || (old_tick != a.tick && active)
        {
            let mut f = view::view(&a, usize::from(size.0), usize::from(size.1), mono);
            if graphics {
                f.picture = sixel::Picture::for_frame(&f, &a);
            }
            screen::render(&mut buf, &f, prev.as_ref(), true_color)?;
            if !buf.is_empty() {
                let mut out = io::stdout().lock();
                out.write_all(&buf)?;
                out.flush()?;
                buf.clear();
            }
            prev = Some(f);
            old_size = size;
            old_tick = a.tick;
            old_time = a.elapsed;
            dirty = false;
        }
        if event::poll(Duration::ZERO)? {
            let frame = prev.as_ref().unwrap();
            let action = match event::read()? {
                Event::Resize(..) => {
                    prev = None;
                    dirty = true;
                    continue;
                }
                Event::FocusGained => {
                    active = true;
                    prev = None;
                    continue;
                }
                Event::FocusLost => {
                    active = false;
                    continue;
                }
                Event::Paste(text) => a.paste(&text),
                Event::Key(k) => {
                    if (size.0 < 25 || size.1 < 10)
                        && k.code != event::KeyCode::Esc
                        && k.code != event::KeyCode::Char('c')
                        && !(k.code == event::KeyCode::F(8) && a.auto_active())
                    {
                        continue;
                    }
                    a.key(k, frame)
                }
                Event::Mouse(m) => match m.kind {
                    MouseEventKind::Down(MouseButton::Left) => {
                        if let Some(hit) = frame.hit(m.column as usize, m.row as usize) {
                            a.hit(hit)
                        } else {
                            continue;
                        }
                    }
                    MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                        a.wheel(m.kind == MouseEventKind::ScrollDown, frame);
                        Ok(())
                    }
                    _ => continue,
                },
            };
            if let Err(e) = action {
                a.fail(format!("{e:#}"));
            }
            dirty = true;
            continue;
        }
        if size.0 >= 25 && size.1 >= 10 {
            a.after_preview()?;
        }
        #[cfg(windows)]
        tokio::select! {
            _=tokio::signal::ctrl_c()=>break,
            _=tokio::time::sleep(Duration::from_millis(16))=>{}
        }
        #[cfg(unix)]
        tokio::select! {
            _=exit.recv()=>break,
            _=hangup.recv()=>break,
            _=interrupted.recv()=>break,
            _=tokio::time::sleep(Duration::from_millis(16))=>{}
        }
    }
    Ok(())
}

/// An isolated tmux socket keeps key bindings out of other sessions.
pub fn tmux(p: &Project, cfg: &Config) -> Result<()> {
    use clap::ValueEnum;
    ensure!(
        !cfg!(windows),
        "Para usar tmux, abre Neo desde WSL. En Windows ejecuta neo directamente."
    );
    let program = env::current_exe()?;
    let mut tmux = std::process::Command::new("tmux");
    tmux.args([
        "-L",
        "neo",
        "-f",
        "/dev/null",
        "new-session",
        "-A",
        "-s",
        &p.key,
        "-c",
    ])
    .arg(&p.root)
    .arg("env")
    .arg("COLORTERM=truecolor")
    .arg(program);
    let model = cfg
        .modelo
        .motor
        .to_possible_value()
        .context("Motor de modelo desconocido")?;
    tmux.arg("--modelo").arg(model.get_name());
    if cfg.ui.reduced_motion {
        tmux.arg("--sin-animacion");
    }
    let status = tmux
        .args([
            ";",
            "bind-key",
            "g",
            "send-keys",
            "C-g",
            ";",
            "set-option",
            "-g",
            "status",
            "off",
        ])
        .status()
        .context("Necesitas tmux para usar neo tmux. También puedes abrir neo directamente.")?;
    ensure!(
        status.success(),
        "No pude abrir la sesión de tmux. Prueba neo sin tmux."
    );
    Ok(())
}
