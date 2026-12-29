use crate::config::{Config, Internet, Paths};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

pub fn seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
pub fn unique() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    format!(
        "{}-{}-{}",
        seconds(),
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    )
}

pub(crate) const PROMPT_PREFIX: &str = ".consulta-";

// Normal exits drop the prompt immediately. After a power loss only the
// holder of the project lock can know that no other session is using it.
fn remove_interrupted_prompts(state: &Path) {
    let Ok(entries) = fs::read_dir(state) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(id) = name.to_str().and_then(|s| s.strip_prefix(PROMPT_PREFIX)) else {
            continue;
        };
        let mut parts = id.split('-');
        if (0..3).all(|_| {
            parts
                .next()
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        }) && parts.next().is_none()
            && entry.file_type().is_ok_and(|kind| kind.is_file())
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}
pub fn cut(text: &str, n: usize) -> &str {
    &text[..text.floor_char_boundary(n.min(text.len()))]
}
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|&c| {
            c == '\n'
                || c == '\t'
                || (!c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        })
        .collect()
}
pub fn private_dir(p: &Path) -> Result<()> {
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    builder.mode(0o700);
    builder.recursive(true).create(p)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        ensure!(
            p.symlink_metadata()?.file_attributes() & 0x400 == 0,
            "Usa una carpeta de datos sin uniones de Windows."
        );
    }
    ensure!(
        p.symlink_metadata()?.is_dir(),
        "Se esperaba un directorio real en {}",
        p.display()
    );
    Ok(())
}
pub fn create_private(p: &Path, bytes: &[u8]) -> Result<()> {
    let mut options = OpenOptions::new();
    #[cfg(unix)]
    options.mode(0o600);
    let mut f = options.create_new(true).write(true).open(p)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}
pub fn save(p: &Path, x: &impl Serialize) -> Result<()> {
    let parent = p.parent().context("Ruta de datos incompleta")?;
    private_dir(parent)?;
    let tmp = parent.join(format!(".guardando-{}", unique()));
    let result = (|| {
        create_private(&tmp, &serde_json::to_vec(x)?)?;
        fs::rename(&tmp, p)?;
        #[cfg(unix)]
        File::open(parent)?.sync_all()?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
fn load<T: DeserializeOwned + Default>(p: &Path) -> Result<T> {
    match fs::read(p) {
        Ok(data) => serde_json::from_slice(&data).with_context(|| {
            format!(
                "Datos incompletos en {}. Conservo el archivo para recuperación.",
                p.display()
            )
        }),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(T::default()),
        Err(e) => Err(e.into()),
    }
}

/// Stable project key. Keep the original path as well, to detect collisions.
fn key(p: &Path) -> String {
    let mut n = 14695981039346656037u64;
    for b in p.as_os_str().as_encoded_bytes() {
        n = (n ^ u64::from(*b)).wrapping_mul(1099511628211);
    }
    format!("neo-{n:016x}")
}
#[derive(Clone, Debug)]
pub struct Project {
    pub root: PathBuf,
    pub name: String,
    pub key: String,
    pub state: PathBuf,
}
impl Project {
    pub fn at(paths: &Paths, dir: &Path) -> Result<Self> {
        let root = crate::access::project_dir(dir)?
            .canonicalize()
            .with_context(|| format!("No encuentro {}", dir.display()))?;
        ensure!(root.is_dir(), "El proyecto debe ser una carpeta");
        let name = clean(&root.file_name().unwrap_or_default().to_string_lossy())
            .replace(['\t', '\n'], " ");
        let key = key(&root);
        let state = paths.state.join("proyectos").join(&key);
        if state.exists() {
            let path = fs::read(state.join("raiz"));
            match path {
                Ok(b) => ensure!(
                    b == root.as_os_str().as_encoded_bytes(),
                    "La clave de esta carpeta ya está en uso"
                ),
                Err(e) if e.kind() == ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(Self {
            root,
            name,
            key,
            state,
        })
    }
    pub fn lock(&self) -> Result<Lease> {
        private_dir(&self.state)?;
        let mut options = OpenOptions::new();
        #[cfg(unix)]
        options.mode(0o600);
        let f = options
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.state.join("lock"))?;
        f.try_lock().map_err(|_| {
            anyhow::anyhow!(
                "Ya estoy en esta carpeta. Consulta neo estado o vuelve a la sesión abierta."
            )
        })?;
        let path = self.state.join("raiz");
        if !path.try_exists()? {
            create_private(&path, self.root.as_os_str().as_encoded_bytes())?;
        }
        ensure!(
            fs::read(&path)? == self.root.as_os_str().as_encoded_bytes(),
            "El proyecto guardado ya tiene otra raíz"
        );
        remove_interrupted_prompts(&self.state);
        let _ = fs::remove_file(self.state.join("parar"));
        Ok(Lease {
            file: f,
            dir: self.state.clone(),
        })
    }
    fn data(&self) -> PathBuf {
        self.state.join("diario.json")
    }
    pub fn journal(&self) -> Result<Journal> {
        load(&self.data())
    }
    pub fn persist(&self, j: &Journal) -> Result<()> {
        save(&self.data(), j)
    }
    pub fn update(&self, phase: &str, info: &str) -> Result<()> {
        save(
            &self.state.join("estado.json"),
            &Status {
                proyecto: self.name.clone(),
                activo: true,
                estado: phase.into(),
                detalle: clean(cut(info, 220)),
                actualizado: seconds(),
            },
        )
    }
    pub fn status(&self) -> Result<Status> {
        if let Ok(lock) = File::open(self.state.join("lock")) {
            match lock.try_lock() {
                Err(std::fs::TryLockError::WouldBlock) => {
                    let mut s: Status = load(&self.state.join("estado.json"))?;
                    s.proyecto = self.name.clone();
                    s.activo = true;
                    return Ok(s);
                }
                Err(std::fs::TryLockError::Error(e)) => return Err(e.into()),
                Ok(()) => lock.unlock()?,
            }
        }
        Ok(Status {
            proyecto: self.name.clone(),
            estado: "en reposo".into(),
            ..Default::default()
        })
    }
    pub fn stop(&self) -> Result<bool> {
        if !self.status()?.activo {
            return Ok(false);
        }
        save(&self.state.join("parar"), &true)?;
        Ok(true)
    }
    pub fn stop_all(paths: &Paths) -> Result<usize> {
        #[cfg(unix)]
        use std::os::unix::ffi::OsStringExt;
        let base = paths.state.join("proyectos");
        if !base.try_exists()? {
            return Ok(0);
        }
        let mut count = 0;
        for entry in fs::read_dir(base)? {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let Ok(bytes) = fs::read(entry.path().join("raiz")) else {
                continue;
            };
            #[cfg(unix)]
            let root = PathBuf::from(std::ffi::OsString::from_vec(bytes));
            #[cfg(windows)]
            let root = match String::from_utf8(bytes) {
                Ok(path) => PathBuf::from(path),
                Err(_) => continue,
            };
            if !root.is_absolute() || key(&root) != entry.file_name().to_string_lossy() {
                continue;
            }
            if let Ok(p) = Self::at(paths, &root)
                && p.state == entry.path()
                && p.stop()?
            {
                count += 1;
            }
        }
        Ok(count)
    }
    pub fn take_stop(&self) -> bool {
        fs::remove_file(self.state.join("parar")).is_ok()
    }
}
pub struct Lease {
    file: File,
    dir: PathBuf,
}
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.dir.join("estado.json"));
        // A concurrently spawned process can inherit this descriptor until exec.
        // Unlock explicitly instead of waiting for the last descriptor to close.
        let _ = self.file.unlock();
    }
}
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct Status {
    pub proyecto: String,
    pub activo: bool,
    pub estado: String,
    pub detalle: String,
    pub actualizado: u64,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Journal {
    pub history: Vec<Turn>,
    pub notes: Vec<String>,
    pub notebook: crate::memory::Notebook,
    pub feature: Option<Feature>,
    pub finished: Vec<Feature>,
    pub sessions: Vec<Session>,
    pub changes: Vec<Change>,
    pub auto_voice: Option<bool>,
    pub internet: Option<Internet>,
    pub dominios: std::collections::BTreeMap<String, bool>,
    pub automation: Option<crate::config::Automation>,
    pub permisos: Option<crate::access::Profile>,
    pub thinking: Option<bool>,
    pub starts: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub history: Vec<Turn>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Turn {
    pub user: String,
    pub reply: String,
    pub remote: bool,
    pub time: u64,
    pub activity: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Change {
    pub path: String,
    pub before: Option<String>,
    pub after: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Feature {
    pub goal: String,
    pub steps: Vec<String>,
    pub evidence: Vec<String>,
    pub started: u64,
    #[serde(default)]
    pub tasks: Vec<crate::odd::Task>,
    #[serde(default)]
    pub log: Vec<String>,
}
impl Feature {
    pub fn report(&self) -> String {
        if !self.tasks.is_empty() {
            return self.document();
        }
        let mut s = format!("Objetivo\n{}\n\nAvances", self.goal);
        for (i, step) in self.steps.iter().enumerate() {
            s.push_str(&format!("\n{}. {step}", i + 1));
        }
        if self.steps.is_empty() {
            s.push_str("\nAún no hay avances.");
        }
        s.push_str("\n\nEvidencias");
        if self.evidence.is_empty() {
            s.push_str("\nFalta verificar el resultado.");
        }
        for (i, ev) in self.evidence.iter().enumerate() {
            s.push_str(&format!("\nE{} · {ev}", i + 1))
        }
        s
    }
}
impl Journal {
    pub fn preferences(&self, cfg: &mut Config) {
        if let Some(mode) = self.automation {
            mode.apply(cfg);
        }
        if let Some(profile) = self.permisos {
            cfg.permisos = profile;
        }
        if let Some(flag) = self.auto_voice {
            cfg.voz.enviar = flag;
        }
        if let Some(mode) = self.internet {
            cfg.web.modo = mode;
        }
        for (domain, allowed) in &self.dominios {
            if !allowed {
                cfg.web.dominios.retain(|entry| entry != domain);
            } else if !cfg.web.dominios.contains(domain)
                && crate::config::Web::check_domain(domain).is_ok()
            {
                cfg.web.dominios.push(domain.clone());
            }
        }
        if let Some(flag) = self.thinking {
            cfg.modelo.pensar = flag;
        }
    }
    pub fn set_thinking(&mut self, cfg: &mut Config, arg: &str) -> Result<()> {
        let enabled = match arg {
            "maximo" | "máximo" | "profundo" => true,
            "bajo" | "rapido" | "rápido" => false,
            "cambiar" | "" => !cfg.modelo.pensar,
            _ => bail!("Usa bajo, maximo o cambiar"),
        };
        self.thinking = Some(enabled);
        cfg.modelo.pensar = enabled;
        Ok(())
    }
    pub fn remember(&mut self, text: &str) -> Result<()> {
        ensure!(
            !text.trim().is_empty() && text.len() <= 3000,
            "Escribe un recuerdo de hasta 3000 bytes"
        );
        if !self.notes.iter().any(|s| s == text) {
            self.notes.push(text.into())
        }
        Ok(())
    }
    pub fn recall(&self, filter: &str) -> String {
        let f = filter.to_lowercase();
        let found: Vec<_> = self
            .notes
            .iter()
            .enumerate()
            .filter(|(_, s)| s.to_lowercase().contains(&f))
            .map(|(i, s)| format!("{}. {s}", i + 1))
            .collect();
        if found.is_empty() {
            "Sin recuerdos que coincidan en esta carpeta.".into()
        } else {
            found.join("\n")
        }
    }
    pub fn plan(&mut self, goal: &str) -> Result<String> {
        if !goal.trim().is_empty() {
            ensure!(
                self.feature.is_none(),
                "Ya hay un objetivo. Usa /plan para verlo o /cerrar al terminar."
            );
            self.feature = Some(Feature {
                goal: goal.into(),
                steps: vec![],
                evidence: vec![],
                started: seconds(),
                tasks: vec![],
                log: vec![],
            });
        }
        Ok(self
            .feature
            .as_ref()
            .map(Feature::report)
            .unwrap_or_else(|| {
                "Sin objetivo activo. Escribe /plan y lo que quieres conseguir.".into()
            }))
    }
    pub fn progress(&mut self, s: &str, evidence: bool) -> Result<()> {
        let f = self
            .feature
            .as_mut()
            .context("Inicia un objetivo con /plan")?;
        ensure!(!s.trim().is_empty(), "Agrega una descripción");
        if evidence {
            f.evidence.push(s.into())
        } else {
            f.steps.push(s.into())
        }
        Ok(())
    }
    pub fn close(&mut self) -> Result<()> {
        let f = self.feature.as_ref().context("No hay un plan abierto")?;
        ensure!(
            !f.evidence.is_empty(),
            "Agrega una comprobación con /evidencia antes de cerrar."
        );
        ensure!(
            f.tasks.iter().all(|t| t.proof.is_some()),
            "Falta vincular evidencia a alguna tarea. Usa /odd verificar T1 E1."
        );
        self.finished.push(self.feature.take().unwrap());
        Ok(())
    }
    pub fn archive(&mut self) {
        if !self.history.is_empty() {
            self.sessions.push(Session {
                id: unique(),
                history: std::mem::take(&mut self.history),
            });
        }
    }
    pub fn resume(&mut self, id: &str) -> Result<()> {
        let Some(i) = self.sessions.iter().position(|s| s.id == id) else {
            bail!("No encuentro esa sesión en esta carpeta")
        };
        let s = self.sessions.remove(i);
        self.archive();
        self.history = s.history;
        Ok(())
    }
    pub fn list(&self) -> String {
        let mut result = format!("Actual · {} turnos", self.history.len());
        for s in self.sessions.iter().rev() {
            let topic = s.history.first().map(|t| cut(&t.user, 60)).unwrap_or("");
            result.push_str(&format!("\n{}  {}", s.id, topic.replace('\n', " ")));
        }
        result
    }
    pub fn add_change(&mut self, c: Change) {
        if self.changes.len() >= 20 {
            self.changes.remove(0);
        }
        self.changes.push(c)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn recordar_y_retomar() {
        let mut j = Journal::default();
        j.history.push(Turn {
            user: "a".into(),
            reply: "b".into(),
            activity: vec![],
            time: 0,
            remote: false,
        });
        j.archive();
        let id = j.sessions[0].id.clone();
        assert!(j.history.is_empty());
        j.resume(&id).unwrap();
        assert_eq!(j.history[0].reply, "b");
        j.plan("Mantén mi objetivo").unwrap();
        assert!(j.plan("reemplazar").is_err());
        assert!(j.close().is_err());
        j.progress("cargo test", true).unwrap();
        j.close().unwrap();
        assert_eq!(j.finished.len(), 1);
    }
    #[test]
    fn protege_terminal() {
        assert_eq!(clean("á\u{1b}[2J\u{7}\u{202e}a"), "á[2Ja");
        assert_eq!(cut("ñ", 1), "");
    }
}
