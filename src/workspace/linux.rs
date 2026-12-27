use super::{MAX_BYTES, Proposal, allowed, validate};
use crate::store::{Change, unique};
use anyhow::{Context, Result, bail, ensure};
use rustix::fs::{self as at, AtFlags, Mode, OFlags, RenameFlags};
use std::{
    fs::{self, File},
    io::{Read, Write},
    os::{fd::AsRawFd, unix::fs::MetadataExt},
    path::{Component, Path},
};

/// Each lookup is relative to a directory descriptor. No path follows a symlink.
pub struct Workspace {
    dir: File,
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
    pub(super) fn get(&self, path: &str) -> Result<Option<String>> {
        let p = validate(path, false)?;
        let dir = self.directory(p.parent().unwrap(), false)?;
        Ok(read_file(&dir, Path::new(p.file_name().unwrap()))?.map(|(s, _)| s))
    }
    pub(super) fn entries(&self, path: &str) -> Result<Vec<(String, bool)>> {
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
pub(super) fn missing(error: &anyhow::Error) -> bool {
    error.downcast_ref::<rustix::io::Errno>() == Some(&rustix::io::Errno::NOENT)
}
