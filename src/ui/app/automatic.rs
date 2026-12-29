//! A trusted interactive session can answer individual, typed proposals.
//! The full session grant only comes from the interactive confirmation.
use super::{App, Kind, Mode, Mood, Overlay, Permission};
use crate::{agent::PermissionKind, config::Internet, store::clean};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Grant {
    Manual,
    Edits,
    Session,
}

impl App {
    pub(super) fn start_editing(&mut self) {
        if !self.demo && self.cfg.starts_with_edits() && self.mode == Mode::Work {
            self.auto = Grant::Edits;
        }
    }

    pub fn auto_active(&self) -> bool {
        self.auto != Grant::Manual && self.can_enable_auto()
    }

    pub fn edits_only(&self) -> bool {
        self.auto == Grant::Edits && self.auto_active()
    }

    fn authorized(&self, kind: PermissionKind) -> bool {
        self.eligible(kind)
            && match self.auto {
                Grant::Manual => false,
                Grant::Edits => kind == PermissionKind::RoutineEdit,
                Grant::Session => true,
            }
    }

    fn can_enable_auto(&self) -> bool {
        self.demo
            || (self.mode == Mode::Work
                && self.cfg.permisos.edits()
                && self.cfg.modelo.blocked().is_none()
                && !self.cfg.modelo.motor.remote())
    }

    fn eligible(&self, kind: PermissionKind) -> bool {
        if self.demo {
            return kind == PermissionKind::Demo;
        }
        self.can_enable_auto()
            && match kind {
                PermissionKind::RoutineEdit | PermissionKind::File => self.cfg.permisos.edits(),
                PermissionKind::Program => self.cfg.permisos.commands(),
                PermissionKind::Memory => self.cfg.gentleman.engram,
                PermissionKind::Web => {
                    self.cfg.web.modo != Internet::Apagado && !self.cfg.web.dominios.is_empty()
                }
                PermissionKind::Manual | PermissionKind::Demo => false,
            }
    }

    pub(crate) fn show_auto_button(&self) -> bool {
        match &self.panel {
            Some(Overlay::Consent(req)) => self.eligible(req.kind),
            None => self.auto_active() || (!self.busy() && self.can_enable_auto()),
            _ => false,
        }
    }

    pub(crate) fn web_label(&self) -> &'static str {
        if self.cfg.web.modo != Internet::Directo && self.authorized(PermissionKind::Web) {
            "auto"
        } else {
            self.cfg.web.modo.label()
        }
    }

    pub(super) fn with_auto_status(&self, report: String) -> String {
        let status = if self.edits_only() {
            "Ediciones automáticas · código y documentos\nPido permiso para archivos especiales y para deshacer. F8 vuelve al modo manual."
        } else if self.auto_active() {
            "Automático activo · F8 para volver al modo manual"
        } else if self.can_enable_auto() {
            "Permisos manuales · F8 para automatizar esta sesión"
        } else if self.cfg.modelo.blocked().is_some() {
            "Modelo local en pausa · F8 desactivado"
        } else if self.cfg.modelo.motor.remote() {
            "Cada envío a NVIDIA requiere tu autorización. F8 solo funciona con un modelo local."
        } else {
            "Solo lectura · F8 requiere permiso para editar"
        };
        let commands = if !self.cfg.permisos.commands() {
            "bloqueados"
        } else if self.authorized(PermissionKind::Program) {
            "automáticos"
        } else {
            "pedir permiso"
        };
        format!(
            "Esta sesión · {status}\nComandos · {commands}\n\nPreferencias de la carpeta\n{report}"
        )
    }

    fn auto_details(&self, waiting: bool) -> String {
        if self.demo {
            return "En este ensayo aceptaré los cambios ficticios sin preguntar. No usaré tus archivos ni ejecutaré comandos.\n\nF8 vuelve al modo manual. Esc detiene la tarea.".into();
        }
        let mut body = String::from(if self.cfg.permisos.commands() {
            "Editaré archivos y ejecutaré comandos y herramientas sin preguntar. Los programas pueden borrar archivos fuera de la carpeta y usar internet con tu cuenta."
        } else {
            "Podré crear, editar y deshacer cambios en esta carpeta sin preguntar. Los comandos seguirán bloqueados."
        });
        if waiting {
            body.push_str("\n\nTambién aceptaré la propuesta que acabas de ver.");
        }
        if self.eligible(PermissionKind::Web) {
            body.push_str(
                "\n\nLos sitios permitidos podrán recibir consultas que genere el modelo.",
            );
        }
        if self.eligible(PermissionKind::Memory) {
            body.push_str("\nPodré guardar notas y planes en Engram.");
        }
        body.push_str(&format!(
            "\n\nCarpeta · {}\n\nF8 vuelve al modo manual. Esc detiene la tarea.",
            self.project.root.display()
        ));
        clean(&body)
    }

    pub(super) fn toggle_auto(&mut self) {
        if self.auto != Grant::Manual
            && !(self.edits_only()
                && matches!(self.panel, Some(Overlay::Consent(_) | Overlay::Auto { .. })))
        {
            self.auto = Grant::Manual;
            if let Some(req) = self.pending_auto.take() {
                self.request_permission(req);
            } else if !self.busy() {
                // Reports show a snapshot of the session's permission state.
                if matches!(self.panel, Some(Overlay::Text { .. })) {
                    self.panel = None;
                }
                self.pose(Mood::Idle, "Permisos manuales");
            }
            return;
        }
        if matches!(self.panel, Some(Overlay::Auto { .. })) {
            self.decide_auto(false);
            return;
        }
        if !self.show_auto_button() {
            if !self.busy() && self.panel.is_none() {
                let reason = if let Some(reason) = self.cfg.modelo.blocked() {
                    reason
                } else if self.cfg.modelo.motor.remote() {
                    "F8 solo funciona con un modelo local. Pulsa F2 para elegir uno. Los envíos a NVIDIA siempre requieren tu permiso."
                } else if !self.cfg.permisos.edits() {
                    "Esta carpeta es de solo lectura. Usa /permisos archivos para permitir ediciones o /permisos confirmar para incluir comandos."
                } else {
                    "Estás en modo de lectura. Pulsa Ctrl+R para volver a editar y después F8."
                };
                self.panel("Modo automático", reason);
            }
            return;
        }
        let waiting = match self.panel.take() {
            Some(Overlay::Consent(req)) => Some(req),
            _ => None,
        };
        self.scroll = 0;
        self.pose(Mood::Ask, "Esperando tu decisión");
        self.panel = Some(Overlay::Auto {
            body: self.auto_details(waiting.is_some()),
            waiting,
        });
    }

    pub(super) fn decide_auto(&mut self, accept: bool) {
        let Some(Overlay::Auto { waiting, .. }) = self.panel.take() else {
            return;
        };
        self.scroll = 0;
        if accept
            && self.can_enable_auto()
            && waiting.as_ref().is_none_or(|req| self.eligible(req.kind))
        {
            self.auto = Grant::Session;
        }
        if let Some(req) = waiting {
            self.request_permission(req);
        } else {
            self.pose(Mood::Idle, "");
        }
    }

    pub(super) fn request_permission(&mut self, req: Permission) {
        self.scroll = 0;
        self.streaming.clear();
        if self.authorized(req.kind) {
            let (mood, preview) = match req.kind {
                PermissionKind::RoutineEdit | PermissionKind::File | PermissionKind::Demo => {
                    (Mood::Type, req.detail.as_str())
                }
                PermissionKind::Web => (Mood::Read, req.detail.lines().next().unwrap_or_default()),
                PermissionKind::Program => (
                    Mood::Test,
                    req.detail.split("\n\n").next().unwrap_or_default(),
                ),
                PermissionKind::Memory => (Mood::Type, "Guardar en Engram"),
                PermissionKind::Manual => unreachable!(),
            };
            self.add(Kind::Preview, preview);
            self.pose(mood, "Automático activo");
            self.pending_auto = Some(req);
        } else {
            self.pose(Mood::Ask, "Esperando tu decisión");
            self.panel = Some(Overlay::Consent(req));
            self.announce = true;
        }
    }

    /// Run only after the preview has been drawn and queued input handled.
    /// Esc drops the sender and F8 converts it back to an ordinary decision.
    pub(crate) fn after_preview(&mut self) -> anyhow::Result<()> {
        if let Some(req) = self.pending_auto.take() {
            if !self.demo && self.project.take_stop() {
                return self.cancel();
            }
            if self.authorized(req.kind) {
                self.status()?;
                let _ = req.reply.send(true);
            } else {
                self.request_permission(req);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{Config, Paths},
        store::{Journal, Project, unique},
    };
    use std::fs;
    use tokio::sync::oneshot::{self, error::TryRecvError};

    fn proposal(kind: PermissionKind) -> (Permission, oneshot::Receiver<bool>) {
        let (reply, rx) = oneshot::channel();
        (
            Permission {
                kind,
                title: "¿Guardo este cambio?".into(),
                detail: "Dato de prueba".into(),
                reply,
            },
            rx,
        )
    }

    #[test]
    fn antes_de_responder_se_puede_revocar_o_detener_el_permiso() {
        let tmp = std::env::temp_dir().join(format!("neo-auto-{}", unique()));
        fs::create_dir(&tmp).unwrap();
        let project = Project::at(
            &Paths {
                config: tmp.join("neo.toml"),
                state: tmp.join("datos"),
            },
            &tmp,
        )
        .unwrap();
        let lock = project.lock().unwrap();
        let mut app = App::new(project, Config::default(), Journal::default(), false);
        app.cfg.gentleman.engram = true;
        app.cfg.voz.enviar = true;
        app.toggle_auto();
        app.decide_auto(true);
        assert!(!app.voice_autosend());
        app.final_text("Una tarea dictada").unwrap();
        assert_eq!(app.input.text, "Una tarea dictada");
        assert!(!app.busy());

        for kind in [
            PermissionKind::File,
            PermissionKind::Program,
            PermissionKind::Web,
            PermissionKind::Memory,
        ] {
            let (req, mut rx) = proposal(kind);
            app.request_permission(req);
            assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
            assert!(app.panel.is_none());
            assert_eq!(app.log.last().unwrap().kind, Kind::Preview);
            app.after_preview().unwrap();
            assert!(rx.try_recv().unwrap());
        }

        let (req, mut rx) = proposal(PermissionKind::File);
        app.request_permission(req);
        app.toggle_auto();
        app.after_preview().unwrap();
        assert_eq!(rx.try_recv(), Err(TryRecvError::Empty));
        assert!(matches!(app.panel, Some(Overlay::Consent(_))));
        app.finish_permission(false);
        assert!(!rx.try_recv().unwrap());

        app.toggle_auto();
        app.decide_auto(true);
        let (req, mut rx) = proposal(PermissionKind::Program);
        app.request_permission(req);
        assert!(app.project.stop().unwrap());
        app.after_preview().unwrap();
        assert_eq!(rx.try_recv(), Err(TryRecvError::Closed));
        assert!(!app.auto_active());
        drop(lock);
        fs::remove_dir_all(tmp).unwrap();
    }
}
