//! Windows opens each component without following reparse points. While a
//! component is in use its handle denies delete/rename access.
use super::{MAX_BYTES, Proposal, allowed, validate};
use crate::store::{Change, unique};
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{ErrorKind, Read, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf, Prefix},
};

const REPARSE_POINT: u32 = 0x400;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;
const SHARE_READ: u32 = 1;
const SHARE_WRITE: u32 = 2;
const READ_ATTRIBUTES: u32 = 0x80;

pub struct Workspace {
    root: PathBuf,
    _parents: Vec<File>,
}

struct Directory {
    path: PathBuf,
    _guards: Vec<File>,
}

pub(super) fn missing(error: &anyhow::Error) -> bool {
    error
        .downcast_ref::<std::io::Error>()
        .is_some_and(|e| e.kind() == ErrorKind::NotFound)
}

fn regular(meta: &Metadata) -> bool {
    meta.file_attributes() & REPARSE_POINT == 0
}

fn guard(path: &Path) -> Result<File> {
    let f = OpenOptions::new()
        .access_mode(READ_ATTRIBUTES)
        .share_mode(SHARE_READ | SHARE_WRITE)
        .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = f.metadata()?;
    ensure!(
        meta.is_dir() && regular(&meta),
        "Se requiere una carpeta sin enlaces ni uniones de Windows."
    );
    Ok(f)
}

fn read_file(path: &Path) -> Result<Option<String>> {
    let f = match OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ)
        .custom_flags(OPEN_REPARSE_POINT)
        .open(path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let m = f.metadata()?;
    ensure!(
        m.is_file() && regular(&m) && winapi_util::file::information(&f)?.number_of_links() == 1,
        "Solo archivos regulares sin enlaces"
    );
    ensure!(m.len() <= MAX_BYTES as u64, "El archivo supera 256 KiB");
    let mut data = String::new();
    f.take(MAX_BYTES as u64 + 1)
        .read_to_string(&mut data)
        .context("Se requiere texto UTF-8")?;
    ensure!(
        data.len() <= MAX_BYTES && !data.contains('\0'),
        "Archivo binario o demasiado grande"
    );
    Ok(Some(data))
}

impl Workspace {
    pub fn new(root: &Path) -> Result<Self> {
        ensure!(
            root.is_absolute() && root.parent().is_some(),
            "Elige una carpeta de proyecto"
        );
        let Some(Component::Prefix(prefix)) = root.components().next() else {
            bail!("Elige una unidad local de Windows.");
        };
        ensure!(
            matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)),
            "Elige una unidad local de Windows."
        );
        let ancestors = root.ancestors().collect::<Vec<_>>();
        let parents = ancestors
            .into_iter()
            .rev()
            .map(guard)
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            root: root.into(),
            _parents: parents,
        })
    }

    fn directory(&self, path: &Path, make: bool) -> Result<Directory> {
        let mut dir = Directory {
            path: self.root.clone(),
            _guards: Vec::new(),
        };
        for part in path.components() {
            if part == Component::CurDir {
                continue;
            }
            let Component::Normal(name) = part else {
                bail!("La ruta sale de la carpeta");
            };
            dir.path.push(name);
            let handle = match guard(&dir.path) {
                Err(e) if make && missing(&e) => {
                    fs::create_dir(&dir.path)?;
                    guard(&dir.path)?
                }
                result => result?,
            };
            dir._guards.push(handle);
        }
        Ok(dir)
    }

    pub(super) fn get(&self, path: &str) -> Result<Option<String>> {
        let p = validate(path, false)?;
        let dir = self.directory(p.parent().unwrap(), false)?;
        read_file(&dir.path.join(p.file_name().unwrap()))
    }

    pub(super) fn entries(&self, path: &str) -> Result<Vec<(String, bool)>> {
        let dir = self.directory(validate(path, true)?, false)?;
        let mut items = vec![];
        for entry in fs::read_dir(&dir.path)?.take(4096) {
            let entry = entry?;
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if !allowed(&name) {
                continue;
            }
            let meta = entry.metadata()?;
            if regular(&meta) && (meta.is_file() || meta.is_dir()) {
                items.push((name, meta.is_dir()));
            }
        }
        items.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        Ok(items)
    }

    pub fn apply(&self, proposal: &Proposal) -> Result<Change> {
        let p = validate(&proposal.path, false)?;
        let dir = self.directory(p.parent().unwrap(), proposal.before.is_none())?;
        let target = dir.path.join(p.file_name().unwrap());
        ensure!(
            read_file(&target)? == proposal.before,
            "El archivo cambió después de la propuesta. Conservé tu versión."
        );
        if let Some(text) = &proposal.after {
            let temp = dir.path.join(format!(".neo-{}", unique()));
            let mut output = OpenOptions::new()
                .create_new(true)
                .write(true)
                .share_mode(0)
                .custom_flags(OPEN_REPARSE_POINT)
                .open(&temp)?;
            let result = (|| -> Result<()> {
                output.write_all(text.as_bytes())?;
                output.sync_all()?;
                drop(output);
                ensure!(
                    read_file(&target)? == proposal.before,
                    "El archivo cambió durante el guardado"
                );
                if proposal.before.is_none() {
                    // NTFS creates this name only if it does not yet exist.
                    fs::hard_link(&temp, &target).context(
                        "No pude crear el archivo sin sobrescribir. Usa una carpeta NTFS.",
                    )?;
                    fs::remove_file(&temp)?;
                } else {
                    fs::rename(&temp, &target)?;
                }
                Ok(())
            })();
            if let Err(e) = result {
                let _ = fs::remove_file(&temp);
                return Err(e);
            }
        } else {
            ensure!(proposal.before.is_some(), "El archivo ya no existe");
            fs::remove_file(&target)?;
        }
        Ok(Change {
            path: proposal.path.clone(),
            before: proposal.before.clone(),
            after: proposal.after.clone().unwrap_or_default(),
        })
    }
}
