mod automatic;
use super::{
    editor::Editor,
    screen::{Frame, Hit},
};
use crate::{
    access::{self, Setting},
    agent::{Event, Job, Mode, Mood, Permission, Running},
    config::{Config, Internet, LocalMode, Motor},
    gentle,
    store::{Journal, Project, clean},
    voice::{self, Dictation, Sound},
};
use anyhow::{Context, Result, bail, ensure};
use automatic::Grant;
use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers as Mod};
use std::time::{Duration, Instant};

pub const MODELS: [Motor; 4] = [Motor::Auto, Motor::Servidor, Motor::Gguf, Motor::Nvidia];
pub const COMMANDS: &[(&str, &str)] = &[
    ("plan", "Ver o iniciar un objetivo"),
    ("odd", "Vincular tareas, pruebas y evidencias"),
    ("consulta", "Investigar sin modificar archivos"),
    ("revisar", "Revisión independiente de solo lectura"),
    ("cambios", "Ver diferencias de Git"),
    ("deshacer", "Revertir mi última edición"),
    ("nueva", "Archivar la conversación actual"),
    ("sesiones", "Ver conversaciones de esta carpeta"),
    ("retomar", "Abrir una sesión por su identificador"),
    ("recordar", "Guardar una decisión local"),
    ("memoria", "Buscar en mis recuerdos"),
    ("olvidar", "Eliminar una nota por su número"),
    ("paso", "Registrar un avance"),
    ("evidencia", "Añadir una comprobación"),
    ("cerrar", "Archivar el objetivo verificado"),
    ("terminados", "Ver objetivos cerrados"),
    ("probar", "Proponer cargo test --locked"),
    ("gentleman", "Ver integraciones disponibles"),
    ("gentle", "Diagnóstico de Gentle AI"),
    ("engram", "Consultar Engram"),
    ("guardar", "Enviar una nota a Engram"),
    ("gga", "Revisar cambios preparados"),
    ("mcp", "Consultar un servidor configurado"),
    ("skills", "Mostrar skills instaladas"),
    ("skill", "Elegir una skill para el siguiente turno"),
    ("modelos", "Seleccionar modelo"),
    ("contexto", "Ver contexto, respuesta y acciones por turno"),
    ("capacidades", "Qué puede hacer Neo en esta carpeta"),
    ("pensar", "Cambiar entre rápido y profundo"),
    ("auto", "Activar o apagar los permisos automáticos"),
    ("automatico", "Configurar planes, memoria y web"),
    ("permisos", "Ver o cambiar el acceso en esta carpeta"),
    ("internet", "Controlar las consultas web"),
    ("web", "Consultar una URL o buscar en la web"),
    ("voz", "Ver o cambiar el modo de dictado"),
    ("mimos", "Acariciar a Neo"),
    ("movimiento", "Activar o quitar la animación"),
    ("ayuda", "Abrir la guía de teclado"),
    ("salir", "Cerrar la terminal de Neo"),
];
pub const HELP: &str = "Escribe una tarea y pulsa Enter. Con / puedes buscar un comando.\n\nTECLADO\nF2        Elegir modelo\nF3        Ver a Neo de cerca o volver\nF4        Cambios de Git\nF8        Permisos automáticos para esta sesión\nF9        Empezar o terminar el dictado\nShift+F9  Cancelarlo o quitarlo si sigue intacto\nAlt+Enter Insertar una línea. También Ctrl+J\n↑ ↓       Recuperar una petición anterior\nRePág     Leer mensajes más antiguos\nAvPág     Volver a los mensajes recientes\nCtrl+R    Alternar entre editar y solo lectura\nCtrl+T    Cambiar el razonamiento del modelo\nCtrl+G    Mostrar u ocultar a Neo\nCtrl+P    Acariciar a Neo\nCtrl+Y    Aceptar la propuesta o activar F8 en su aviso\nN / Esc   Rechazar la propuesta\nEsc       Detener el turno o cerrar esta vista\nCtrl+C    Detener, limpiar el borrador o salir\nCtrl+D    Salir cuando el editor esté vacío\n\nSEGUIMIENTO\n/automatico           Ver actividad y preferencias\n/automatico activar   Usar planes, Engram y web\n/automatico local     Conservar el trabajo en este equipo\n\nACCESO A LA CARPETA\n/auto                 Activar o apagar el modo automático\n/permisos             Consultar mi acceso\n/permisos lectura     Solo leer archivos\n/permisos archivos    Proponer cambios\n/permisos confirmar   Proponer cambios y comandos\n\nUN OBJETIVO LARGO\n/plan Agregar exportación a CSV\n/paso Ya elegimos el formato de fechas\n/probar\n/evidencia Revisé una exportación en español\n/cerrar\n\nCon F8 activo, siempre revisas el dictado antes de enviarlo. Ningún texto dictado concede permisos.\nSi tienes activa la captura de ratón, mantén Shift para seleccionar texto en terminales compatibles.";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    User,
    Cat,
    Note,
    Error,
    Tool,
    Preview,
}
pub struct Block {
    pub kind: Kind,
    pub text: String,
}
pub enum Overlay {
    Portrait,
    Text {
        title: String,
        body: String,
    },
    Models {
        index: usize,
    },
    Consent(Permission),
    Auto {
        body: String,
        waiting: Option<Permission>,
    },
}
pub struct App {
    pub project: Project,
    pub cfg: Config,
    pub journal: Journal,
    pub(super) log: Vec<Block>,
    pub(super) wrapped: std::cell::RefCell<Option<super::view::WrappedLog>>,
    pub input: Editor,
    pub demo: bool,
    pub quit: bool,
    pub show_cat: bool,
    pub panel: Option<Overlay>,
    pub mood: Mood,
    pub message: String,
    pub streaming: String,
    pub scroll: usize,
    pub selected: usize,
    pub task: Option<Running>,
    pub voice: Option<Dictation>,
    pub voice_level: u8,
    pub partial: String,
    pub mode: Mode,
    pub skill: Option<String>,
    pub tick: u64,
    pub elapsed: u64,
    pub announce: bool,
    pub drafts: Vec<String>,
    started: Instant,
    interaction: Instant,
    pose_start: Instant,
    voice_send_revision: Option<u64>,
    history: Option<usize>,
    scratch: String,
    failures: Vec<Instant>,
    prefix: bool,
    // A session grant belongs only to this interactive App. Never restore it
    // from a file or pass it to a worker, child process or model.
    auto: Grant,
    pending_auto: Option<Permission>,
}
impl App {
    pub fn new(project: Project, mut cfg: Config, journal: Journal, demo: bool) -> Self {
        let now = Instant::now();
        journal.preferences(&mut cfg);
        let mut a = Self {
            project,
            cfg,
            journal,
            demo,
            log: vec![],
            wrapped: Default::default(),
            input: Editor::default(),
            quit: false,
            show_cat: true,
            panel: None,
            mood: Mood::Idle,
            message: String::new(),
            streaming: String::new(),
            scroll: 0,
            selected: 0,
            task: None,
            voice: None,
            voice_level: 0,
            partial: String::new(),
            mode: Mode::Work,
            skill: None,
            tick: 0,
            elapsed: 0,
            announce: false,
            drafts: vec![],
            started: now,
            pose_start: now,
            interaction: now,
            voice_send_revision: None,
            history: None,
            scratch: String::new(),
            failures: Vec::new(),
            prefix: false,
            auto: Grant::Manual,
            pending_auto: None,
        };
        a.reload();
        a.start_editing();
        a
    }
    fn reload(&mut self) {
        self.auto = Grant::Manual;
        self.pending_auto = None;
        self.wrapped.get_mut().take();
        self.log.clear();
        self.drafts.clear();
        for t in &self.journal.history {
            if t.remote != self.cfg.modelo.motor.remote() {
                continue;
            }
            self.drafts.push(t.user.clone());
            self.log.push(Block {
                kind: Kind::User,
                text: t.user.clone(),
            });
            self.log.extend(t.activity.iter().map(|s| Block {
                kind: Kind::Tool,
                text: s.clone(),
            }));
            self.log.push(Block {
                kind: Kind::Cat,
                text: t.reply.clone(),
            });
        }
        self.history = None;
        self.scroll = 0;
        self.mood = Mood::Idle;
        self.message.clear();
    }
    fn persist(&self) -> Result<()> {
        if !self.demo {
            self.project.persist(&self.journal)?;
        }
        Ok(())
    }
    fn status(&self) -> Result<()> {
        if !self.demo {
            self.project.update(self.mood.name(), &self.message)?;
        }
        Ok(())
    }
    pub fn add(&mut self, kind: Kind, text: impl Into<String>) {
        self.wrapped.get_mut().take();
        self.log.push(Block {
            kind,
            text: clean(&text.into()),
        });
        self.scroll = 0;
    }
    pub fn fail(&mut self, error: impl Into<String>) {
        self.add(Kind::Error, error);
        self.pose(Mood::Error, "Puedes volver a intentar");
    }
    fn pose(&mut self, mood: Mood, text: &str) {
        if self.mood != mood || mood == Mood::Pet {
            self.pose_start = Instant::now();
            self.tick = 0;
        }
        self.mood = mood;
        self.message = clean(text);
    }
    pub fn portrait_open(&self) -> bool {
        matches!(self.panel, Some(Overlay::Portrait))
    }

    pub(super) fn portrait(&self) -> super::cat::Image {
        super::cat::image(
            self.mood,
            self.tick,
            self.cfg.ui.reduced_motion,
            self.voice_level,
            self.portrait_open(),
        )
    }

    pub fn busy(&self) -> bool {
        self.task.is_some() || self.voice.is_some()
    }
    pub fn matches(&self) -> Vec<(&'static str, &'static str)> {
        if self.busy() || self.panel.is_some() {
            return vec![];
        }
        if let Some(q) = self.input.text.strip_prefix('/')
            && !q.contains(char::is_whitespace)
        {
            return COMMANDS
                .iter()
                .copied()
                .filter(|(cmd, _)| cmd.starts_with(q))
                .collect();
        }
        vec![]
    }
    pub fn tick(&mut self) {
        self.tick = if self.cfg.ui.reduced_motion {
            0
        } else {
            self.pose_start.elapsed().as_millis() as u64 / 125
        };
        if self.busy() {
            self.elapsed = self.started.elapsed().as_secs();
        }
        if !self.busy() && matches!(self.panel, None | Some(Overlay::Portrait)) {
            if self.mood == Mood::Pet && self.pose_start.elapsed() > Duration::from_millis(1500) {
                self.pose(Mood::Idle, "");
            }
            if self.interaction.elapsed().as_secs() > 55 && self.mood == Mood::Idle {
                self.pose(Mood::Sleep, "")
            }
        }
    }
    fn touched(&mut self) {
        self.interaction = Instant::now();
        if self.mood == Mood::Sleep {
            self.pose(Mood::Idle, "");
        }
    }
    fn panel(&mut self, title: &str, body: impl Into<String>) {
        self.panel = Some(Overlay::Text {
            title: title.into(),
            body: clean(&body.into()),
        });
        self.scroll = 0;
    }
    pub(super) fn engines(&self) -> &'static [Motor] {
        if self.cfg.modelo.modo_local == LocalMode::Hibrido {
            &[Motor::Auto, Motor::Gguf, Motor::Nvidia]
        } else {
            &MODELS
        }
    }
    fn models(&mut self) {
        let index = self
            .engines()
            .iter()
            .position(|&m| m == self.cfg.modelo.motor)
            .unwrap_or(0);
        self.panel = Some(Overlay::Models { index });
        self.scroll = 0;
    }
    fn choose(&mut self, index: usize) {
        let Some(&motor) = self.engines().get(index) else {
            return;
        };
        let remote = self.cfg.modelo.motor.remote();
        if self.cfg.modelo.motor != motor {
            self.auto = Grant::Manual;
        }
        self.cfg.modelo.motor = motor;
        self.panel = None;
        if remote != self.cfg.modelo.motor.remote() {
            self.reload();
            self.skill = None;
        }
        let label = if self.cfg.modelo.blocked().is_some() {
            "Modelo local en pausa"
        } else if self.cfg.modelo.hybrid() {
            "GPU + RAM · CPU si falta CUDA"
        } else if self.cfg.modelo.cpu_only() {
            "GGUF local en CPU"
        } else {
            self.cfg.modelo.motor.label()
        };
        self.pose(Mood::Idle, label);
    }
    fn start(&mut self, job: Job) {
        self.panel = None;
        self.started = Instant::now();
        self.elapsed = 0;
        self.pose(Mood::Think, "Empezando");
        self.streaming.clear();
        self.scroll = 0;
        self.task = Some(Running::start(job, &self.cfg, &self.project, &self.journal));
    }
    fn ask(&mut self, text: String, mode: Mode) {
        if text.trim().is_empty() {
            return;
        }
        self.drafts.push(text.clone());
        self.add(Kind::User, &text);
        let job = if self.demo {
            Job::Demo(text)
        } else {
            Job::Chat {
                prompt: text,
                mode,
                skill: self.skill.take(),
            }
        };
        self.start(job);
    }
    fn advance_history(&mut self, back: bool) {
        if self.drafts.is_empty() {
            return;
        }
        if self.history.is_none() {
            if !back {
                return;
            }
            self.scratch = self.input.text.clone();
        }
        let cur = self.history.unwrap_or(self.drafts.len());
        let n = if back { cur.saturating_sub(1) } else { cur + 1 };
        if n >= self.drafts.len() {
            self.input.set(self.scratch.clone());
            self.history = None;
        } else {
            self.input.set(self.drafts[n].clone());
            self.history = Some(n);
        }
        self.selected = 0;
    }
    fn finish_permission(&mut self, yes: bool) {
        if let Some(Overlay::Consent(ask)) = self.panel.take() {
            let _ = ask.reply.send(yes);
            self.pose(
                Mood::Think,
                if yes {
                    "Autorizado una vez"
                } else {
                    "Cancelando la propuesta"
                },
            );
        }
        self.scroll = 0;
    }
    pub fn cancel(&mut self) -> Result<()> {
        let was_audio = self.voice.take().is_some();
        self.voice_send_revision = None;
        self.pending_auto = None;
        if !was_audio {
            self.auto = Grant::Manual;
        }
        self.panel = None;
        self.task = None;
        self.streaming.clear();
        self.partial.clear();
        self.scroll = 0;
        self.pose(
            Mood::Idle,
            if was_audio {
                "Dictado cancelado"
            } else {
                "Turno interrumpido"
            },
        );
        if !was_audio {
            self.add(
                Kind::Note,
                "Detuve el turno. Los cambios ya guardados se conservan.",
            );
        }
        self.status()
    }
    pub(crate) fn voice_autosend(&self) -> bool {
        self.cfg.voz.enviar
            && !self.auto_active()
            && !self.cfg.modelo.motor.remote()
            && self.cfg.modelo.blocked().is_none()
    }
    fn microphone(&mut self) -> Result<()> {
        if let Some(d) = &mut self.voice {
            d.stop();
            return Ok(());
        }
        ensure!(
            !self.demo,
            "El ensayo no usa el micrófono. Abre neo para dictar."
        );
        self.failures
            .retain(|t| t.elapsed() < Duration::from_secs(10));
        ensure!(
            self.failures.len() < 3,
            "Pausé el micrófono tras tres fallos. Intenta de nuevo en unos segundos."
        );
        match Dictation::start(&self.cfg.voz, &self.project) {
            Ok(d) => {
                self.voice = Some(d);
                self.voice_level = 0;
                self.partial.clear();
                self.started = Instant::now();
                // Disarming F8 halfway through dictation must not send it.
                self.voice_send_revision = self.voice_autosend().then_some(self.input.revision);
                self.elapsed = 0;
                self.pose(Mood::Listen, "F9 para terminar");
                self.status()?;
            }
            Err(e) => {
                self.failures.push(Instant::now());
                return Err(e);
            }
        }
        Ok(())
    }
    fn final_text(&mut self, text: &str) -> Result<()> {
        let intact = self.voice_send_revision.take() == Some(self.input.revision);
        let send = voice::may_send(
            text,
            self.voice_autosend(),
            intact && self.input.text.is_empty(),
            !self.cfg.modelo.motor.remote(),
        );
        if send {
            self.ask(text.into(), self.mode);
        } else {
            if !self.input.dictate(text) {
                self.panel("Copia el dictado. El borrador está lleno.", text);
                self.pose(Mood::Idle, "Texto pendiente");
            } else {
                self.pose(Mood::Idle, "Revisa el texto y pulsa Enter");
            }
            self.status()?;
        }
        Ok(())
    }
    pub fn drain(&mut self) -> Result<()> {
        use tokio::sync::mpsc::error::TryRecvError;
        while let Some(voice) = &mut self.voice {
            let event = match voice.events.try_recv() {
                Ok(s) => s,
                Err(TryRecvError::Empty) => break,
                Err(_) => Sound::Done(Err(anyhow::anyhow!("Se detuvo la captura."))),
            };
            match event {
                Sound::Level { volume, seconds } => {
                    self.voice_level = volume;
                    self.elapsed = seconds;
                }
                Sound::Preview(text) => {
                    if self.mood == Mood::Listen {
                        self.partial = text;
                    }
                }
                Sound::Decoding => {
                    self.pose(Mood::Transcribe, "Whisper · local");
                    self.status()?;
                }
                Sound::Done(result) => {
                    self.voice = None;
                    self.partial.clear();
                    match result {
                        Ok(s) => {
                            self.failures.clear();
                            self.final_text(&s)?;
                        }
                        Err(e) => {
                            self.failures.push(Instant::now());
                            self.fail(format!("{e:#}"));
                            self.status()?;
                        }
                    }
                    break;
                }
            }
        }
        while let Some(task) = &mut self.task {
            let event = match task.events.try_recv() {
                Ok(e) => e,
                Err(TryRecvError::Empty) => break,
                Err(_) => Event::Done(Err(anyhow::anyhow!("El agente se interrumpió."))),
            };
            if !self.demo {
                task.record(&event, &self.project, &mut self.journal)?;
            }
            match event {
                Event::Configured(_) => {
                    self.auto = Grant::Manual;
                    self.journal.preferences(&mut self.cfg);
                }
                Event::State(m, s) => {
                    self.pose(m, &s);
                    self.streaming.clear();
                }
                Event::Activity(s) => self.add(Kind::Tool, s),
                Event::Delta(text) => {
                    if self.streaming.is_empty() {
                        self.pose(Mood::Type, "Preparando respuesta");
                    }
                    self.streaming.push_str(&text);
                }
                Event::Approval(req) => {
                    self.request_permission(req);
                    break;
                }
                Event::Done(result) => {
                    self.task = None;
                    self.streaming.clear();
                    self.panel = None;
                    match result {
                        Ok(message) => {
                            self.add(Kind::Cat, message);
                            self.pose(Mood::Happy, "Turno terminado");
                        }
                        Err(e) => {
                            let msg = format!("{e:#}");
                            if e.is::<crate::agent::Declined>() {
                                self.add(Kind::Note, msg);
                                self.pose(Mood::Idle, "Acción rechazada");
                            } else {
                                self.fail(msg);
                            }
                        }
                    }
                    self.announce = true;
                    self.interaction = Instant::now();
                    self.status()?;
                    break;
                }
                _ => (),
            }
        }
        Ok(())
    }
    fn command(&mut self, line: &str) -> Result<()> {
        let (cmd, raw) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let arg = raw.trim();
        if self.demo {
            ensure!(
                matches!(
                    cmd,
                    "salir" | "ayuda" | "mimos" | "movimiento" | "nueva" | "auto"
                ),
                "En el ensayo escribe una tarea para practicar los permisos. Abre neo para trabajar con tu carpeta."
            );
        }
        let required = || -> Result<&str> {
            ensure!(!arg.is_empty(), "Agrega el texto después de /{cmd}");
            Ok(arg)
        };
        match cmd {
            "auto" => {
                ensure!(arg.is_empty(), "Escribe /auto sin argumentos o pulsa F8.");
                self.toggle_auto();
            }
            "salir" | "exit" => self.quit = true,
            "modelos" | "models" => self.models(),
            "contexto" => self.panel(
                "Contexto del modelo",
                crate::model::context_report(&self.cfg, &self.journal),
            ),
            "capacidades" => self.panel(
                "Qué puedo hacer aquí",
                crate::agent::capabilities(&self.cfg, &self.project, &self.journal, self.mode),
            ),
            "ayuda" | "help" => self.panel("Atajos y comandos", HELP),
            "mimos" => self.pose(Mood::Pet, "¡Gracias por los mimos!"),
            "movimiento" => self.cfg.ui.reduced_motion = !self.cfg.ui.reduced_motion,
            "pensar" => {
                self.journal.set_thinking(&mut self.cfg, arg)?;
                self.persist()?;
                self.pose(
                    Mood::Idle,
                    if self.cfg.modelo.pensar {
                        "Razonamiento profundo"
                    } else {
                        "Respuesta rápida"
                    },
                );
            }
            "automatico" | "automático" => {
                if arg.is_empty() {
                    self.panel(
                        "Seguimiento de Neo",
                        self.with_auto_status(access::automation_report(&self.cfg, &self.journal)),
                    );
                } else {
                    use clap::ValueEnum;
                    let mode = crate::config::Automation::from_str(arg, false)
                        .map_err(|_| anyhow::anyhow!("Usa /automatico activar, local o apagar."))?;
                    self.start(Job::Setting(Setting::Automation(mode)));
                }
            }
            "permisos" => {
                if !arg.is_empty() {
                    use clap::ValueEnum;
                    let profile = crate::access::Profile::from_str(arg, false).map_err(|_| {
                        anyhow::anyhow!("Usa /permisos lectura, archivos o confirmar.")
                    })?;
                    if profile.edits() && !self.cfg.permisos.edits()
                        || profile.commands() && !self.cfg.permisos.commands()
                    {
                        self.start(Job::Setting(Setting::Profile(profile)));
                        return Ok(());
                    }
                    self.journal.permisos = Some(profile);
                    self.persist()?;
                    self.auto = Grant::Manual;
                    self.cfg.permisos = profile;
                }
                self.panel(
                    "Permisos de Neo",
                    self.with_auto_status(crate::access::report(&self.cfg, &self.project)),
                );
            }
            "internet" => {
                if !arg.is_empty() {
                    let change = Setting::internet(self.cfg.web.modo, arg)?;
                    if matches!(change, Setting::Domain { allow: true, .. })
                        || matches!(change, Setting::Web(Internet::Directo))
                            && self.cfg.web.modo != Internet::Directo
                        || matches!(change, Setting::Web(Internet::Automatico))
                            && !self.cfg.web.modo.automatic()
                    {
                        self.start(Job::Setting(change));
                        return Ok(());
                    }
                    change.set(&mut self.journal);
                    self.persist()?;
                    self.auto = Grant::Manual;
                    self.journal.preferences(&mut self.cfg);
                }
                self.panel(
                    "Consultas de internet",
                    self.with_auto_status(self.cfg.web.report()),
                );
            }
            "web" => self.start(Job::Web(required()?.into())),
            "cambios" => self.start(Job::Diff),
            "deshacer" => self.start(Job::Undo),
            "nueva" => {
                self.journal.archive();
                self.persist()?;
                self.reload();
            }
            "sesiones" => self.panel("Sesiones · /retomar ID", self.journal.list()),
            "retomar" => {
                self.journal.resume(required()?)?;
                self.persist()?;
                self.reload();
            }
            "memoria" => self.panel("Recuerdos de esta carpeta", self.journal.recall(arg)),
            "recordar" => {
                self.journal.remember(required()?)?;
                self.persist()?;
                self.add(Kind::Note, "Lo recordaré en este proyecto.");
            }
            "olvidar" => {
                let n = required()?
                    .parse::<usize>()
                    .context("Usa el número que muestra /memoria")?;
                ensure!(
                    (1..=self.journal.notes.len()).contains(&n),
                    "No existe ese recuerdo."
                );
                self.journal.notes.remove(n - 1);
                self.persist()?;
                self.add(Kind::Note, "Eliminé esa nota de la memoria local.");
            }
            "odd" => {
                use crate::odd::ResultView;
                match crate::odd::handle(&mut self.journal, arg)? {
                    ResultView::Show(view) => self.panel("ODD · Documento del proyecto", view),
                    ResultView::Save(view) => {
                        self.persist()?;
                        self.panel("ODD · Datos guardados en esta carpeta", view);
                    }
                    ResultView::Job(job) => self.start(job),
                }
            }
            "plan" => {
                let summary = self.journal.plan(arg)?;
                if !arg.is_empty() {
                    self.persist()?;
                }
                self.panel("Objetivo del proyecto", summary);
            }
            "paso" | "evidencia" => {
                self.journal.progress(required()?, cmd == "evidencia")?;
                self.persist()?;
                self.add(Kind::Note, "Actualicé el plan. Consúltalo con /plan.");
            }
            "cerrar" => {
                self.journal.close()?;
                self.persist()?;
                self.add(
                    Kind::Note,
                    "Objetivo archivado. Puedes verlo en /terminados.",
                );
            }
            "terminados" => {
                let archive = self
                    .journal
                    .finished
                    .iter()
                    .rev()
                    .map(|f| f.report())
                    .collect::<Vec<_>>()
                    .join("\n\n");
                self.panel(
                    "Objetivos cerrados",
                    if archive.is_empty() {
                        "Sin objetivos archivados.".into()
                    } else {
                        archive
                    },
                );
            }
            "consulta" => self.ask(required()?.into(), Mode::Read),
            "revisar" if arg.is_empty() || arg == "--probar" => {
                let test = arg == "--probar";
                self.add(Kind::User, crate::agent::review_title(test));
                self.start(Job::ReviewGit { test })
            }
            "revisar" => self.ask(arg.into(), Mode::Review),
            "probar" => self.start(Job::Command(crate::agent::test_command())),
            "gentleman" => self.panel("Herramientas de Gentleman", gentle::inventory(&self.cfg)),
            "gentle" => self.start(Job::GentleDoctor),
            "engram" => self.start(Job::EngramRead(arg.into())),
            "guardar" => self.start(Job::EngramSave(required()?.into())),
            "gga" => self.start(Job::Gga),
            "skills" => self.panel(
                "Skills disponibles",
                gentle::catalog(&self.cfg, &self.project),
            ),
            "skill" => {
                ensure!(
                    !self.cfg.modelo.motor.remote(),
                    "Selecciona un modelo local para usar las skills."
                );
                if arg.is_empty() {
                    self.skill = None;
                } else {
                    gentle::skill_text(&self.cfg, &self.project, arg)?;
                    self.skill = Some(arg.into());
                }
                self.add(
                    Kind::Note,
                    if self.skill.is_some() {
                        format!("Usaré {arg} en el siguiente turno.")
                    } else {
                        "Quité la skill pendiente.".into()
                    },
                );
            }
            "mcp" => {
                let mut tokens = required()?.splitn(3, ' ');
                let server = tokens.next().unwrap().to_owned();
                let tool = if let Some(name) = tokens.next() {
                    Some((
                        name.into(),
                        serde_json::from_str(tokens.next().unwrap_or("{}"))
                            .context("Usa /mcp servidor herramienta {…}")?,
                    ))
                } else {
                    None
                };
                self.start(Job::Mcp { server, tool });
            }
            "voz" => {
                if !arg.is_empty() {
                    let flag = match arg {
                        "esperar" => false,
                        "mandar" => true,
                        _ => bail!("Usa /voz esperar o /voz mandar"),
                    };
                    self.cfg.voz.enviar = flag;
                    self.journal.auto_voice = Some(flag);
                    self.persist()?;
                }
                let mut voice = self.cfg.voz.clone();
                let review = voice.enviar && self.auto_active();
                voice.enviar = self.voice_autosend();
                let mut info = voice::info(&voice);
                if review {
                    info.push_str("\n\nMientras F8 esté activo, revisa el dictado y pulsa Enter para enviarlo.");
                }
                self.panel("Dictado · /voz esperar o /voz mandar", info)
            }
            _ => bail!("No conozco /{cmd}. Pulsa F1 para ver la ayuda."),
        }
        Ok(())
    }
    fn submit(&mut self) -> Result<()> {
        if self.busy() || self.panel.is_some() {
            return Ok(());
        }
        let options = self.matches();
        if !options.is_empty() {
            let cmd = options[self.selected.min(options.len() - 1)].0;
            if self.input.text != format!("/{cmd}") {
                self.input.set(format!("/{cmd} "));
                self.selected = 0;
                return Ok(());
            }
        }
        // Keep the editor (including /consulta or /revisar) intact. A model
        // switch must never send the draft, nor change a read-only request.
        let draft = self.input.text.trim();
        // Standalone searches keep the next model skill and don't need F2.
        let search = draft
            .strip_prefix("/consulta")
            .filter(|arg| arg.starts_with(char::is_whitespace))
            .map_or(draft, str::trim);
        if !self.demo
            && let Some(query) = self.mode.web_only(&self.cfg, search)
        {
            let text = self.input.take();
            self.history = None;
            self.selected = 0;
            self.add(Kind::User, text.trim());
            self.drafts.push(text);
            self.start(Job::Web(query));
            return Ok(());
        }
        let target = match draft
            .strip_prefix('/')
            .and_then(|s| s.split_whitespace().next())
        {
            Some("gga") => Some(Motor::Servidor),
            Some("consulta" | "revisar") => Some(self.cfg.modelo.motor),
            None if !draft.is_empty() => Some(self.cfg.modelo.motor),
            _ => None,
        };
        if !self.demo
            && let Some(reason) = target.and_then(|m| self.cfg.modelo.modo_local.blocked(m))
        {
            self.panel(
                "Sin enviar",
                format!(
                    "Conservé tu borrador. Pulsa Esc y luego F2 para elegir modelo.\n\n{reason}"
                ),
            );
            return Ok(());
        }
        let text = self.input.take();
        let trimmed = text.trim();
        self.history = None;
        self.selected = 0;
        if let Some(line) = trimmed.strip_prefix('/') {
            if let Err(e) = self.command(line) {
                self.input.set(text);
                return Err(e);
            }
        } else {
            self.ask(trimmed.into(), self.mode);
        }
        Ok(())
    }
    fn scroll_by(&mut self, down: bool, n: usize, frame: &Frame) {
        if self.portrait_open() {
            return;
        }
        let to_end = if self.panel.is_some() { !down } else { down };
        self.scroll = if to_end {
            self.scroll.saturating_sub(n)
        } else {
            (self.scroll + n).min(frame.scroll_max)
        };
    }
    pub fn wheel(&mut self, down: bool, frame: &Frame) {
        self.scroll_by(down, 3, frame);
    }
    fn tab(&mut self, n: usize) {
        let options = self.matches();
        if let Some((c, _)) = options.get(n) {
            self.input.set(format!("/{c} "));
            self.selected = 0;
        }
    }
    pub fn key(&mut self, key: KeyEvent, frame: &Frame) -> Result<()> {
        use KeyCode::*;
        let ctrl = key.modifiers.contains(Mod::CONTROL);
        let shift = key.modifiers.contains(Mod::SHIFT);
        if key.kind == KeyEventKind::Release {
            return Ok(());
        }
        self.touched();
        let k = key.code;
        if matches!(k, PageUp | PageDown) {
            self.scroll_by(k == PageDown, (frame.h / 2).max(1), frame);
            return Ok(());
        }
        if k == F(8) && key.modifiers == Mod::NONE && key.kind == KeyEventKind::Press {
            self.toggle_auto();
            return Ok(());
        }
        let model_count = self.engines().len();
        if let Some(panel) = &mut self.panel {
            let mut choice = None;
            match panel {
                Overlay::Auto { .. } | Overlay::Consent(_) => {
                    let accept = k == Char('y')
                        && key.modifiers == Mod::CONTROL
                        && key.kind == KeyEventKind::Press;
                    if accept || matches!(k, Esc | Char('n' | 'N')) || ctrl && k == Char('c') {
                        if matches!(panel, Overlay::Auto { .. }) {
                            self.decide_auto(accept);
                        } else {
                            self.finish_permission(accept);
                        }
                    } else if matches!(k, Up | Down) {
                        self.scroll_by(k == Down, 1, frame);
                    }
                }
                Overlay::Portrait => match k {
                    Esc | F(3) | Enter | Char('q') => self.panel = None,
                    Char('c') if ctrl => self.panel = None,
                    Char('p') if ctrl => self.hit(Hit::Cat)?,
                    Char('d') if ctrl && self.input.text.is_empty() => self.quit = true,
                    _ => (),
                },
                Overlay::Models { index } => match k {
                    Esc | F(2) => self.panel = None,
                    Up => *index = (*index + model_count - 1) % model_count,
                    Down | Tab => *index = (*index + 1) % model_count,
                    Enter => choice = Some(*index),
                    Char('c') if ctrl => self.panel = None,
                    _ => (),
                },
                Overlay::Text { .. } => {
                    if matches!(k, Esc | Enter | F(1) | Char('q')) || ctrl && k == Char('c') {
                        self.panel = None;
                        self.scroll = 0;
                    } else if matches!(k, Up | Down) {
                        self.scroll_by(k == Down, 1, frame);
                    }
                }
            }
            if let Some(i) = choice {
                self.choose(i);
            }
            return Ok(());
        }
        if self.prefix {
            self.prefix = false;
            if k == Char('g') {
                self.show_cat = !self.show_cat;
                return Ok(());
            }
        }
        if matches!(k, Esc) || ctrl && k == Char('c') {
            if self.busy() {
                self.cancel()?;
            } else if !self.input.text.is_empty() {
                self.input.take();
                self.history = None;
                self.selected = 0;
            } else if ctrl {
                self.quit = true
            } else {
                self.scroll = 0;
            }
            return Ok(());
        }
        if ctrl && k == Char('g') {
            self.show_cat = !self.show_cat;
            return Ok(());
        }
        if ctrl && k == Char('b') {
            self.prefix = true;
            return Ok(());
        }
        if matches!(k, F(9) | F(21)) && self.task.is_none() {
            if shift || k == F(21) {
                if self.voice.is_some() {
                    self.cancel()?;
                } else if self.input.undo_voice() {
                    self.pose(Mood::Idle, "Retiré el dictado");
                }
            } else {
                self.microphone()?;
            }
            return Ok(());
        }
        if self.busy() {
            return Ok(());
        }
        if ctrl {
            match k {
                Char('d') if self.input.text.is_empty() => self.quit = true,
                Char('r') => self.hit(Hit::Read)?,
                Char('p') => self.hit(Hit::Cat)?,
                Char('t') => self.hit(Hit::Think)?,
                Char('j') => self.input.insert("\n"),
                Char('w') => self.input.erase_word(),
                Char('a') => self.input.home(),
                Char('e') => self.input.end(),
                Char('u') => {
                    self.input.take();
                    self.history = None;
                    self.selected = 0;
                }
                _ => {}
            }
            return Ok(());
        }
        let choices = self.matches();
        match k {
            F(1) => self.panel("Atajos y comandos", HELP),
            F(2) if !self.demo => self.models(),
            F(3) => self.hit(Hit::Zoom)?,
            F(4) if !self.demo => self.start(Job::Diff),
            Enter if shift || key.modifiers.contains(Mod::ALT) => self.input.insert("\n"),
            Enter => self.submit()?,
            Tab => self.tab(self.selected),
            Up | Down if !choices.is_empty() => {
                self.selected = if k == Up {
                    (self.selected + choices.len() - 1) % choices.len()
                } else {
                    (self.selected + 1) % choices.len()
                };
            }
            Up | Down => {
                if !self.input.vertical(k == Down) {
                    self.advance_history(k == Up)
                }
            }
            Left => self.input.left(),
            Right => self.input.right(),
            Home => self.input.home(),
            End => self.input.end(),
            Delete => {
                self.input.delete();
                self.selected = 0;
            }
            Backspace => {
                self.input.backspace();
                self.selected = 0;
            }
            Char(c) if !key.modifiers.contains(Mod::ALT) => {
                self.input.insert(&c.to_string());
                self.selected = 0;
                self.scroll = 0;
            }
            _ => {}
        }
        Ok(())
    }
    pub fn paste(&mut self, text: &str) -> Result<()> {
        if !self.busy() && self.panel.is_none() {
            ensure!(
                self.input.text.len() + text.replace('\t', "    ").len()
                    <= crate::model::MAX_REQUEST_BYTES,
                "El texto pegado supera los 512 KiB."
            );
            self.input.insert(text);
            self.selected = 0;
        }
        Ok(())
    }
    pub fn hit(&mut self, hit: Hit) -> Result<()> {
        self.touched();
        if hit == Hit::Auto {
            self.toggle_auto();
            return Ok(());
        }
        if let Some(panel) = &self.panel {
            match (panel, hit) {
                (Overlay::Portrait, Hit::Close | Hit::Zoom) => self.panel = None,
                (Overlay::Portrait, Hit::Cat) => self.pose(Mood::Pet, "¡Gracias por los mimos!"),
                (Overlay::Auto { .. }, Hit::EnableAuto) => self.decide_auto(true),
                (Overlay::Auto { .. }, Hit::Close) => self.decide_auto(false),
                (Overlay::Consent(_), Hit::Reject) => self.finish_permission(false),
                (Overlay::Models { .. }, Hit::Select(i)) => self.choose(i),
                (Overlay::Text { .. } | Overlay::Models { .. }, Hit::Close) => {
                    self.panel = None;
                    self.scroll = 0;
                }
                _ => {}
            }
            return Ok(());
        }
        if self.busy() {
            if hit == Hit::Stop {
                self.cancel()?
            } else if hit == Hit::Voice && self.voice.is_some() {
                self.microphone()?
            }
            return Ok(());
        }
        match hit {
            Hit::Cat => self.pose(Mood::Pet, "¡Gracias por los mimos!"),
            Hit::Zoom => self.panel = Some(Overlay::Portrait),
            Hit::Context if !self.demo => self.command("contexto")?,
            Hit::Model if !self.demo => self.models(),
            Hit::Help => self.panel("Atajos y comandos", HELP),
            Hit::Voice => self.microphone()?,
            Hit::Submit => self.submit()?,
            Hit::Focus => self.input.cursor = self.input.text.len(),
            Hit::Motion => self.cfg.ui.reduced_motion = !self.cfg.ui.reduced_motion,
            Hit::Think if !self.demo => self.command("pensar")?,
            Hit::Web if !self.demo => self.command("internet")?,
            Hit::Tracking if !self.demo => self.command("automatico")?,
            Hit::Read if !self.cfg.permisos.edits() && !self.demo => self.command("permisos")?,
            Hit::Read => {
                self.auto = Grant::Manual;
                self.mode = if self.mode == Mode::Read {
                    Mode::Work
                } else {
                    Mode::Read
                };
                self.pose(Mood::Idle, "");
            }
            Hit::Select(n) => self.tab(n),
            Hit::Close if self.demo => self.quit = true,
            Hit::Commands if self.input.text.is_empty() => self.input.insert("/"),
            _ => {}
        }
        Ok(())
    }
}
