use crate::store::{Change, cut, unique};
use anyhow::{Context, Result, bail, ensure};
use rustix::fs::{self as at, AtFlags, Mode, OFlags, RenameFlags};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::{Component, Path, PathBuf},
};

const MAX_BYTES: usize = 256 * 1024;
const MAX_DIFF: usize = 64 * 1024;

/// Each lookup is relative to a directory descriptor. No path follows a symlink.
pub struct Workspace {
    dir: File,
}
pub struct Proposal {
    path: String,
    before: Option<String>,
    after: Option<String>,
}
impl Proposal {
    pub fn undo(c: &Change) -> Self {
        Self {
            path: c.path.clone(),
            before: Some(c.after.clone()),
            after: c.before.clone(),
        }
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn preview(&self) -> String {
        let a = self.before.as_deref().unwrap_or("");
        let b = self.after.as_deref().unwrap_or("");
        let verb = match (&self.before, &self.after) {
            (None, _) => "Crear",
            (_, None) => "Quitar",
            _ => "Editar",
        };
        let mut out = format!("{verb} {}\n", self.path);
        let left: Vec<_> = a.split_inclusive('\n').collect();
        let right: Vec<_> = b.split_inclusive('\n').collect();
        let common = left.iter().zip(&right).take_while(|(x, y)| x == y).count();
        let end = left[common..]
            .iter()
            .rev()
            .zip(right[common..].iter().rev())
            .take_while(|(x, y)| x == y)
            .count();
        out.push_str(&format!("@@ línea {} @@\n", common + 1));
        for (prefix, lines) in [
            (' ', &left[common.saturating_sub(2)..common]),
            ('-', &left[common..left.len() - end]),
            ('+', &right[common..right.len() - end]),
            (' ', &right[right.len() - end..][..end.min(2)]),
        ] {
            for line in lines {
                out.push(prefix);
                out.push_str(&line.replace('\r', "␍").replace('\t', "→   "));
                if !line.ends_with('\n') {
                    out.push_str(" ⏎ (sin salto final)\n");
                }
            }
        }
        out
    }
}

fn allowed(s: &str) -> bool {
    let s = s.to_lowercase();
    !s.chars()
        .any(|c| c.is_control() || matches!(c,'\\'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        && (!s.starts_with('.')
            || matches!(
                s.as_str(),
                ".gitignore" | ".editorconfig" | ".dockerignore" | ".env.example"
            ))
        && !matches!(
            s.as_str(),
            "target"
                | "node_modules"
                | "__pycache__"
                | "credentials"
                | "secrets"
                | "auth.json"
                | "kubeconfig"
                | "id_rsa"
                | "id_ed25519"
                | "id_dsa"
                | "id_ecdsa"
                | "neo.toml"
                | "diario.json"
        )
        && ![
            ".pem",
            ".key",
            ".p12",
            ".pfx",
            ".kdbx",
            ".env",
            ".gguf",
            ".jks",
            ".keystore",
        ]
        .iter()
        .any(|ext| s.ends_with(ext))
        && !["secret.", "secrets.", "credentials.", "token.", "tokens."]
            .iter()
            .any(|p| s.starts_with(p))
}
pub(crate) fn reviewable(path: &str) -> bool {
    validate(path, false).is_ok()
}
fn validate(path: &str, dir: bool) -> Result<&Path> {
    ensure!(
        !path.is_empty() && path.len() <= 1024 && path.split('/').count() < 64,
        "Ruta vacía o demasiado larga"
    );
    let p = Path::new(path);
    for c in p.components() {
        match c {
            Component::Normal(n) if n.to_str().is_some_and(allowed) => (),
            Component::CurDir => (),
            _ => bail!("Ruta protegida o fuera de la carpeta del proyecto"),
        }
    }
    ensure!(
        dir || (!path.ends_with('/') && p.file_name().is_some()),
        "Falta el nombre del archivo"
    );
    Ok(p)
}
fn read_file(dir: &File, path: &Path) -> Result<Option<(String, u32)>> {
    let fd = match at::openat(
        dir,
        path,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK,
        Mode::empty(),
    ) {
        Ok(fd) => fd,
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let file = File::from(fd);
    let m = file.metadata()?;
    ensure!(
        m.is_file() && m.nlink() == 1,
        "Solo archivos regulares sin enlaces"
    );
    ensure!(m.len() <= MAX_BYTES as u64, "El archivo supera 256 KiB");
    let mut s = String::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_string(&mut s)
        .context("Se requiere texto UTF-8")?;
    ensure!(
        s.len() <= MAX_BYTES && !s.contains('\0'),
        "Archivo binario o demasiado grande"
    );
    Ok(Some((s, m.mode() & 0o777)))
}
impl Workspace {
    pub fn new(root: &Path) -> Result<Self> {
        ensure!(
            root.is_absolute() && root.parent().is_some(),
            "Elige una carpeta de proyecto"
        );
        let dir: File = at::open(
            root,
            OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::RDONLY | OFlags::CLOEXEC,
            Mode::empty(),
        )?
        .into();
        Ok(Self { dir })
    }
    fn directory(&self, path: &Path, make: bool) -> Result<File> {
        let mut d = self.dir.try_clone()?;
        for part in path.components() {
            if part == Component::CurDir {
                continue;
            }
            let Component::Normal(name) = part else {
                bail!("La ruta sale de la carpeta")
            };
            let flags = OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::RDONLY;
            let next = match at::openat(&d, name, flags, Mode::empty()) {
                Err(rustix::io::Errno::NOENT) if make => {
                    at::mkdirat(&d, name, Mode::from_raw_mode(0o755))?;
                    at::openat(&d, name, flags, Mode::empty())?
                }
                other => other?,
            };
            d = next.into();
        }
        Ok(d)
    }
    fn get(&self, path: &str) -> Result<Option<String>> {
        let p = validate(path, false)?;
        let dir = self.directory(p.parent().unwrap(), false)?;
        Ok(read_file(&dir, Path::new(p.file_name().unwrap()))?.map(|(s, _)| s))
    }
    pub fn read(&self, path: &str) -> Result<String> {
        self.get(path)?
            .context("No encuentro el archivo en este proyecto")
    }
    pub fn lines(&self, path: &str, start: usize, count: usize) -> Result<String> {
        let data = self.read(path)?;
        let mut result = String::new();
        for (i, l) in data
            .lines()
            .enumerate()
            .skip(start.saturating_sub(1))
            .take(count.clamp(1, 400))
        {
            result.push_str(&format!("{} | {}\n", i + 1, cut(l, 4000)));
            if result.len() > 12000 {
                result.push_str("… continúa con otra lectura");
                break;
            }
        }
        Ok(result)
    }
    fn entries(&self, path: &str) -> Result<Vec<(String, bool)>> {
        let d = self.directory(validate(path, true)?, false)?;
        let mut out = vec![];
        for entry in fs::read_dir(format!("/proc/self/fd/{}", d.as_raw_fd()))?.take(4096) {
            let e = entry?;
            let Some(name) = e.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !allowed(&name) {
                continue;
            }
            let kind = e.file_type()?;
            if kind.is_file() || kind.is_dir() {
                out.push((name, kind.is_dir()));
            }
        }
        out.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Ok(out)
    }
    pub fn list(&self, path: &str) -> Result<String> {
        let mut items = String::new();
        for (mut name, dir) in self.entries(path)?.into_iter().take(400) {
            if dir {
                name.push('/');
            }
            items.push_str(&name);
            items.push('\n');
        }
        if items.is_empty() {
            items.push_str("Sin archivos visibles.")
        }
        Ok(items)
    }
    pub fn search(&self, needle: &str) -> Result<String> {
        ensure!(
            !needle.trim().is_empty(),
            "Falta el texto que quieres buscar"
        );
        let mut todo = vec![PathBuf::new()];
        let mut out = String::new();
        let mut inspected = 0;
        while let Some(path) = todo.pop() {
            let Some(s) = path.to_str() else { continue };
            let Ok(entries) = self.entries(if s.is_empty() { "." } else { s }) else {
                continue;
            };
            for (name, dir) in entries {
                if inspected >= 1500 || out.len() > 10000 {
                    out.push_str("… búsqueda limitada");
                    return Ok(out);
                }
                inspected += 1;
                let p = path.join(name);
                if dir {
                    todo.push(p);
                    continue;
                }
                let Some(filename) = p.to_str() else { continue };
                let Ok(data) = self.read(filename) else {
                    continue;
                };
                for (i, line) in data.lines().enumerate() {
                    if line.contains(needle) {
                        out.push_str(&format!("{filename}:{} · {}\n", i + 1, cut(line, 400)));
                        if out.len() > 10000 {
                            break;
                        }
                    }
                }
            }
        }
        if out.is_empty() {
            out.push_str("Sin coincidencias en el texto consultado.")
        }
        Ok(out)
    }
    pub fn create(&self, path: &str, text: &str) -> Result<Proposal> {
        validate(path, false)?;
        match self.get(path) {
            Ok(None) => (),
            Ok(Some(_)) => bail!("El archivo ya existe. Usa editar."),
            Err(e) if e.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT) => {}
            Err(e) => return Err(e),
        }
        proposal(path, None, text.into())
    }
    pub fn edit(&self, path: &str, old: &str, new: &str) -> Result<Proposal> {
        let a = self.read(path)?;
        ensure!(
            !old.is_empty() && a.matches(old).count() == 1,
            "El texto original debe aparecer una sola vez. Lee el archivo de nuevo y añade contexto."
        );
        ensure!(old != new, "El cambio propuesto es idéntico");
        let b = a.replacen(old, new, 1);
        proposal(path, Some(a), b)
    }
    /// Call only after showing this exact proposal and receiving explicit consent.
    pub fn apply(&self, p: &Proposal) -> Result<Change> {
        let path = validate(&p.path, false)?;
        let dir = self.directory(path.parent().unwrap(), p.before.is_none())?;
        let name = Path::new(path.file_name().unwrap());
        let current = read_file(&dir, name)?;
        ensure!(
            current.as_ref().map(|t| &t.0) == p.before.as_ref(),
            "El archivo cambió después de la propuesta. Conservé tu versión."
        );
        if let Some(text) = &p.after {
            let tmp = format!(".neo-{}", unique());
            let mut output: File = at::openat(
                &dir,
                tmp.as_str(),
                OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC,
                Mode::from_raw_mode(0o600),
            )?
            .into();
            let result = (|| -> Result<()> {
                output.write_all(text.as_bytes())?;
                if let Some((_, mode)) = &current {
                    at::fchmod(&output, Mode::from_raw_mode(*mode))?;
                }
                output.sync_all()?;
                ensure!(
                    read_file(&dir, name)? == current,
                    "El archivo cambió durante el guardado"
                );
                let flags = if p.before.is_none() {
                    RenameFlags::NOREPLACE
                } else {
                    RenameFlags::empty()
                };
                at::renameat_with(&dir, tmp.as_str(), &dir, name, flags)?;
                Ok(())
            })();
            if let Err(e) = result {
                let _ = at::unlinkat(&dir, tmp.as_str(), AtFlags::empty());
                return Err(e);
            }
        } else {
            ensure!(current.is_some(), "El archivo ya no existe");
            at::unlinkat(&dir, name, AtFlags::empty())?;
        }
        dir.sync_all()?;
        Ok(Change {
            path: p.path.clone(),
            before: p.before.clone(),
            after: p.after.clone().unwrap_or_default(),
        })
    }
}
fn proposal(path: &str, before: Option<String>, text: String) -> Result<Proposal> {
    ensure!(
        text.len() <= MAX_BYTES && !text.contains('\0'),
        "El archivo propuesto supera 256 KiB o incluye datos binarios"
    );
    ensure!(
        crate::store::clean(&text.replace('\r', "")) == text.replace('\r', ""),
        "La propuesta contiene caracteres de control ocultos"
    );
    let p = Proposal {
        path: path.into(),
        before,
        after: Some(text),
    };
    ensure!(
        p.preview().len() <= MAX_DIFF,
        "Divide la propuesta en cambios más pequeños para poder revisarla"
    );
    Ok(p)
}
