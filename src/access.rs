//! Capabilities selected by the user, separate from the operating system's rights.
use crate::{
    config::{Automation, Config, Internet},
    store::{Journal, Project},
};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Lectura,
    Archivos,
    #[default]
    Confirmar,
}

impl Profile {
    pub fn label(self) -> &'static str {
        match self {
            Self::Lectura => "lectura",
            Self::Archivos => "archivos",
            Self::Confirmar => "confirmar",
        }
    }

    pub fn edits(self) -> bool {
        self != Self::Lectura
    }

    pub fn commands(self) -> bool {
        self == Self::Confirmar
    }

    pub fn require_edit(self) -> Result<()> {
        ensure!(
            self.edits(),
            "Esta carpeta está en solo lectura. Consulta /permisos."
        );
        Ok(())
    }

    pub fn require_command(self) -> Result<()> {
        ensure!(
            self.commands(),
            "El perfil de esta carpeta bloquea los comandos. Consulta /permisos."
        );
        Ok(())
    }
}

#[cfg(target_os = "linux")]
pub fn in_wsl() -> bool {
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .is_ok_and(|s| s.to_ascii_lowercase().contains("microsoft"))
}

#[cfg(not(target_os = "linux"))]
pub fn in_wsl() -> bool {
    false
}

pub fn platform() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if in_wsl() {
        "Linux en WSL · las unidades de Windows conservan sus permisos"
    } else {
        "Linux"
    }
}

#[cfg(target_os = "linux")]
fn windows_drive(path: &str) -> Result<bool> {
    let b = path.as_bytes();
    if b.len() < 2 || !b[0].is_ascii_alphabetic() || b[1] != b':' {
        ensure!(
            !path.starts_with(r"\\"),
            "Usa una unidad local o una ruta de Linux."
        );
        return Ok(false);
    }
    ensure!(
        matches!(b.get(2), Some(b'/' | b'\\'))
            && !path.contains(char::is_control)
            && !path[2..].contains(':')
            && !path[2..].split(['/', '\\']).any(|s| s == "..")
            && path[2..]
                .split(['/', '\\'])
                .any(|s| !s.is_empty() && s != "."),
        r"Elige una carpeta local, por ejemplo C:\Proyectos\app."
    );
    Ok(true)
}

/// Only the user's -C argument may select a root. Tool paths stay relative.
pub fn project_dir(dir: &Path) -> Result<PathBuf> {
    #[cfg(target_os = "linux")]
    if let Some(value) = dir.to_str()
        && windows_drive(value)?
    {
        use anyhow::Context;
        ensure!(
            in_wsl(),
            "Las rutas de Windows requieren WSL. Usa una carpeta de Linux."
        );
        let output = std::process::Command::new("/usr/bin/wslpath")
            .args(["-u", value])
            .output()
            .context("No pude ejecutar wslpath para abrir esta carpeta")?;
        let path =
            PathBuf::from(std::str::from_utf8(&output.stdout)?.trim_end_matches(['\r', '\n']));
        ensure!(
            output.status.success() && path.is_absolute(),
            "WSL no pudo traducir esta ruta."
        );
        return Ok(path);
    }
    Ok(dir.to_owned())
}

#[cfg(target_os = "linux")]
fn rights(path: &Path) -> String {
    use rustix::fs::{Access, access};
    let allowed = |flag| {
        if access(path, flag | Access::EXEC_OK).is_ok() {
            "sí"
        } else {
            "no"
        }
    };
    format!(
        "Acceso a la carpeta · leer {} · escribir {}",
        allowed(Access::READ_OK),
        allowed(Access::WRITE_OK)
    )
}

#[cfg(windows)]
fn rights(path: &Path) -> String {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_LIST_DIRECTORY: u32 = 0x01;
    const FILE_ADD_FILE: u32 = 0x02;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    let allowed = |right| {
        if std::fs::OpenOptions::new()
            .access_mode(right)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .is_ok()
        {
            "sí"
        } else {
            "no"
        }
    };
    format!(
        "Acceso a la carpeta · leer {} · crear archivos {} · Windows comprueba cada archivo",
        allowed(FILE_LIST_DIRECTORY),
        allowed(FILE_ADD_FILE)
    )
}

pub fn report(c: &Config, p: &Project) -> String {
    format!(
        "Sistema · {}\nCarpeta · {}\n{}\nPerfil · {}\nWeb · {}\n\n/permisos lectura    Consultar el proyecto.\n/permisos archivos   También crear, editar y deshacer.\n/permisos confirmar  También proponer comandos, GGA y MCP.\n\nEn modo manual, Ctrl+Y autoriza una sola propuesta y Esc la rechaza. Los comandos pueden acceder a archivos fuera de la carpeta y a la red con tu cuenta.\n\n/internet controla la web. Los perfiles conservan el historial y las integraciones de lectura que hayas configurado.",
        platform(),
        p.root.display(),
        rights(&p.root),
        c.permisos.label(),
        c.web.modo.label()
    )
}

#[derive(Clone, Debug)]
pub enum Setting {
    Profile(Profile),
    Web(Internet),
    Domain { host: String, allow: bool },
    Automation(Automation),
}

impl Setting {
    pub fn internet(current: Internet, input: &str) -> Result<Self> {
        let mut words = input.split_whitespace();
        let action = words.next().unwrap_or("");
        if matches!(action, "permitir" | "bloquear") {
            let host = words.next().unwrap_or("").to_ascii_lowercase();
            ensure!(words.next().is_none(), "Elige un solo dominio.");
            crate::config::Web::check_domain(&host)?;
            return Ok(Self::Domain {
                host,
                allow: action == "permitir",
            });
        }
        Ok(Self::Web(current.select(input)?))
    }

    pub fn set(&self, journal: &mut Journal) {
        match self {
            Self::Profile(profile) => journal.permisos = Some(*profile),
            Self::Web(mode) => journal.internet = Some(*mode),
            Self::Domain { host, allow } => {
                journal.dominios.insert(host.clone(), *allow);
            }
            Self::Automation(mode) => {
                journal.automation = Some(*mode);
                if *mode != Automation::Activar || journal.internet != Some(Internet::Directo) {
                    journal.internet = None;
                }
            }
        }
    }

    pub fn details(&self) -> String {
        match self {
            Self::Domain { host, allow: true } => {
                return format!("Permitir lecturas HTTPS de {host} en esta carpeta. Con la web automática, el sitio podrá recibir tus consultas sin otra confirmación.");
            }
            Self::Domain { allow: false, .. } => "Bloquearé este dominio en esta carpeta.",
            Self::Automation(Automation::Activar) => {
                "Neo podrá consultar sitios permitidos con tus palabras, preparar planes y actualizar el resumen de Engram con rutas relativas y resultados. Los permisos automáticos de F8 se activan por separado."
            }
            Self::Automation(Automation::Local) => {
                "Guardaré los planes y la actividad solo en el equipo. Apagaré las consultas web y la conexión con Engram para esta carpeta."
            }
            Self::Automation(Automation::Apagar) => {
                "Detendré el seguimiento, las consultas web y la conexión con Engram. Conservaré los planes y las notas que ya guardaste."
            }
            Self::Web(Internet::Automatico) => {
                "Web automática. Podré enviar tus términos a los sitios permitidos. Si el modelo agrega datos, te preguntaré en modo manual."
            }
            Self::Web(Internet::Directo) => {
                "Buscaré sin pedir permiso en los sitios permitidos. Podrán recibir términos y direcciones que el modelo añada a la consulta. Los filtros de privacidad tienen límites. Los permisos de archivos, comandos y NVIDIA se mantienen."
            }
            Self::Web(Internet::Pregunta) => "Pediré autorización para cada consulta web.",
            Self::Web(Internet::Apagado) => "Apagaré las consultas web para esta carpeta.",
            Self::Profile(Profile::Lectura) => "Solo podré consultar archivos.",
            Self::Profile(Profile::Archivos) => {
                "Perfil archivos. Podré proponerte crear, editar y deshacer cambios dentro del proyecto. Este cambio desactiva F8 en la sesión actual."
            }
            Self::Profile(Profile::Confirmar) => {
                "Perfil confirmar. Podré proponer ediciones y ejecutar comandos, GGA y servidores MCP con tu cuenta. Los programas pueden salir de la carpeta y acceder a la red. Este cambio desactiva F8 en la sesión actual."
            }
        }.into()
    }
}

/// The CLI can report what will happen on startup. Only the running chat
/// knows whether the user has granted or revoked permissions with F8.
pub fn startup_report(c: &Config, j: &Journal) -> String {
    let edits = if c.starts_with_edits() {
        "ediciones automáticas de código y documentos"
    } else if !c.permisos.edits() {
        "solo lectura"
    } else {
        "ediciones con autorización"
    };
    let commands = if c.permisos.commands() {
        "pedir permiso"
    } else {
        "bloqueados"
    };
    let special = if c.starts_with_edits() {
        "\nArchivos especiales · pedir permiso"
    } else {
        ""
    };
    format!(
        "Al abrir el chat · {edits}{special}\nComandos · {commands}\n\n{}",
        automation_report(c, j)
    )
}

pub fn automation_report(c: &Config, j: &Journal) -> String {
    let follow = if c.gentleman.automatico {
        "activo"
    } else {
        "apagado"
    };
    let missing =
        c.gentleman.engram && crate::config::executable(&c.gentleman.bin_engram).is_none();
    let memory = if !c.gentleman.engram {
        "apagado"
    } else if missing {
        "pendiente de instalación"
    } else if j.notebook.pending {
        "resumen pendiente"
    } else {
        "habilitado"
    };
    let mut text = format!(
        "Seguimiento · {follow}\nEngram · {memory}\nWeb · {}\nPermisos · {}",
        c.web.modo.label(),
        c.permisos.label()
    );
    if let Some(plan) = &j.feature {
        let goal = plan.goal.split_whitespace().collect::<Vec<_>>().join(" ");
        text.push_str(&format!("\n\nObjetivo · {}", crate::store::cut(&goal, 240)));
        if !plan.tasks.is_empty() {
            let done = plan.tasks.iter().filter(|t| t.proof.is_some()).count();
            text.push_str(&format!(
                "\nTareas verificadas · {done} de {}",
                plan.tasks.len()
            ));
        }
        text.push_str("\n/odd   Ver tareas y evidencias");
    }
    let log = j.notebook.report();
    if !log.is_empty() {
        text.push_str("\n\nActividad reciente · esta carpeta");
        for line in log.lines().rev() {
            text.push('\n');
            text.push_str(line);
        }
    }
    text.push_str("\n\n/automatico activar  Planes, Engram y web\n/automatico local    Solo planes y memoria local\n/automatico apagar   Detener las tres funciones\n/internet            Ajustar la web\n\nEn el chat, F8 controla los permisos de la sesión.");
    if missing {
        text.push_str(
            "\n\nPara instalar Engram desde la terminal\nneo instalar --gentleman engram --aplicar",
        );
    }
    text
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn solo_convierte_carpetas_locales_de_windows() {
        for path in [r"C:\Proyectos\Mi app", "d:/prueba", r"E:\Árbol\uno"] {
            assert!(windows_drive(path).unwrap());
        }
        for path in [
            r"C:\",
            "C:relativo",
            r"\\servidor\docs",
            r"C:\proyecto\..\otro",
            r"C:\carpeta:datos",
        ] {
            assert!(windows_drive(path).is_err(), "{path}");
        }
        for path in ["/home/mi proyecto", "proyecto", "."] {
            assert_eq!(project_dir(Path::new(path)).unwrap(), Path::new(path));
        }
    }
}
