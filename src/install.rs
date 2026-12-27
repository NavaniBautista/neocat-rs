//! Optional, versioned tools under Neo's own data directory.
//! Verify each artifact before extracting it and never edit shell or agent settings.
use crate::{
    config::{Gentleman, Paths, executable},
    process,
    store::{private_dir, unique},
};
use anyhow::{Context, Result, ensure};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    fs::{self, DirBuilder, Permissions},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, clap::ValueEnum)]
pub enum Package {
    Todos,
    Gga,
    Engram,
    GentleAi,
}
struct Tool {
    name: &'static str,
    version: &'static str,
    archive: Option<&'static str>,
}
const ENGRAM: Tool = Tool {
    name: "engram",
    version: "3.9.0",
    archive: Some("aaea383d0c99e7c134718c79326c748891672d1387b6e42c1e429ed00aa3eb98"),
};
const GENTLE: Tool = Tool {
    name: "gentle-ai",
    version: "5.4.0",
    archive: Some("9130fcb2cc74e7b1e837edcbfe5f02783b2a3491641953765cb2e3a3e6f827b9"),
};
const GGA: Tool = Tool {
    name: "gga",
    version: "2.10.1",
    archive: None,
};
const GGA_REF: &str = "1124c3672f082c56b033c4e23a30e95d0e8cd593";
const SCRIPTS: &[(&str, &str)] = &[
    (
        "bin/gga",
        "3ec0bc5610382ed24fee75dca1ea50c6da2b204ae87ea728b328eadab658e30c",
    ),
    (
        "lib/providers.sh",
        "1cb4b9ad327252845ff3d04dffaa5bf6154a7e164bf45b828cefe829996c2e51",
    ),
    (
        "lib/cache.sh",
        "37d9149d915d58cb2a710e795fae44fb2a3b0771e7e6b7eb1b088bc1fab97ae1",
    ),
    (
        "lib/pr_mode.sh",
        "a4335d2167ba3530cf56c7a328f0a5ad18921a8896217f1263b4d497f5fdb9fb",
    ),
    (
        "LICENSE",
        "9fc5c013ae76c50bf923dd938284bdb70a50df3f7662485146b6c16bb9473389",
    ),
];
impl Tool {
    fn folder(&self, paths: &Paths) -> PathBuf {
        paths
            .state
            .join("herramientas")
            .join(format!("{}-{}", self.name, self.version))
    }
    fn program(&self, paths: &Paths) -> PathBuf {
        self.folder(paths).join("bin").join(self.name)
    }
}
pub fn resolve(paths: &Paths, g: &mut Gentleman) {
    for (tool, p) in [
        (&GGA, &mut g.bin_gga),
        (&ENGRAM, &mut g.bin_engram),
        (&GENTLE, &mut g.bin_gentle),
    ] {
        if p.as_path() == Path::new(tool.name)
            && let Some(installed) = executable(&tool.program(paths))
        {
            *p = installed;
        }
    }
}

struct Staging(PathBuf);
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const MAX_BYTES: u64 = 32 * 1024 * 1024;
async fn fetch(
    from: Option<&Path>,
    relative: &str,
    url: &str,
    dest: &Path,
    digest: &str,
) -> Result<()> {
    let parent = dest.parent().context("Falta el directorio de descarga")?;
    private_dir(parent)?;
    if let Some(root) = from {
        let source = root.join(relative);
        let meta = source
            .symlink_metadata()
            .with_context(|| format!("Falta {}", source.display()))?;
        ensure!(
            meta.is_file() && meta.len() <= MAX_BYTES,
            "Se esperaba un archivo normal de hasta 32 MiB"
        );
        fs::copy(&source, dest)?;
    } else {
        let mut curl = process::command(Path::new("curl"), parent)?;
        curl.args([
            "--disable",
            "--fail",
            "--show-error",
            "--silent",
            "--location",
            "--max-redirs",
            "5",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "180",
            "--max-filesize",
            "33554432",
            "--output",
        ])
        .arg(dest)
        .arg("--")
        .arg(url);
        let result = process::capture(curl, 185, 2500).await?;
        ensure!(
            result.status.success(),
            "Descarga fallida de {relative}. {}",
            result.summary()
        );
    }
    let mut sha = process::command(Path::new("sha256sum"), parent)?;
    sha.arg("--")
        .arg(dest.file_name().context("Falta el nombre de la descarga")?);
    let result = process::capture(sha, 30, 512).await?;
    ensure!(
        result.status.success() && result.stdout.split_whitespace().next() == Some(digest),
        "La suma SHA-256 de {relative} no coincide. Descarté la descarga."
    );
    Ok(())
}
async fn install_one(paths: &Paths, tool: &Tool, from: Option<&Path>) -> Result<()> {
    let target = tool.folder(paths);
    let parent = target
        .parent()
        .context("Falta la carpeta de herramientas")?;
    private_dir(parent)?;
    let tmp = parent.join(format!(".preparando-{}", unique()));
    DirBuilder::new().mode(0o700).create(&tmp)?;
    let work = Staging(tmp);
    let bin = work.0.join("bin");
    private_dir(&bin)?;
    let name = tool.name;
    let v = tool.version;
    if let Some(hash) = tool.archive {
        ensure!(
            cfg!(all(target_os = "linux", target_arch = "x86_64")),
            "El instalador de {name} requiere Linux x86-64. Puedes indicar un ejecutable propio en neo.toml."
        );
        let file = format!("{name}_{v}_linux_amd64.tar.gz");
        let url = format!(
            "https://github.com/Gentleman-Programming/{name}/releases/download/v{v}/{file}"
        );
        let archive = work.0.join("descarga.tar.gz");
        fetch(from, &file, &url, &archive, hash).await?;
        let mut tar = process::command(Path::new("tar"), &bin)?;
        tar.args([
            "--extract",
            "--gzip",
            "--no-same-owner",
            "--no-same-permissions",
            "--file",
        ])
        .arg(&archive)
        .arg("--")
        .arg(name);
        let r = process::capture(tar, 45, 1200).await?;
        ensure!(
            r.status.success(),
            "No pude extraer {name}. {}",
            r.summary()
        );
        fs::remove_file(archive)?;
    } else {
        for (file, digest) in SCRIPTS {
            let url = format!(
                "https://raw.githubusercontent.com/Gentleman-Programming/gentleman-guardian-angel/{GGA_REF}/{file}"
            );
            fetch(
                from,
                &format!("guardian-{v}/{file}"),
                &url,
                &work.0.join(file),
                digest,
            )
            .await?;
        }
    }
    let program = bin.join(name);
    ensure!(
        program.symlink_metadata()?.is_file(),
        "Falta el ejecutable {name}"
    );
    fs::set_permissions(program, Permissions::from_mode(0o700))?;
    renameat_with(CWD, &work.0, CWD, &target, RenameFlags::NOREPLACE)?;
    Ok(())
}
pub async fn install(
    paths: &Paths,
    group: Package,
    apply: bool,
    from: Option<&Path>,
) -> Result<String> {
    let items: &[Tool] = match group {
        Package::Todos => &[GGA, ENGRAM, GENTLE],
        Package::Gga => &[GGA],
        Package::Engram => &[ENGRAM],
        Package::GentleAi => &[GENTLE],
    };
    let mut report = String::new();
    let mut errors = Vec::new();
    for tool in items {
        let destination = tool.program(paths);
        let label = format!("{} {} · {}", tool.name, tool.version, destination.display());
        let status = if executable(&destination).is_some() {
            "Conservo"
        } else if !apply {
            "Instalaría"
        } else {
            match install_one(paths, tool, from).await {
                Ok(()) => "Instalado",
                Err(e) => {
                    errors.push(format!("{} · {e:#}", tool.name));
                    "Pendiente"
                }
            }
        };
        report.push_str(&format!("{status} · {label}\n"));
    }
    if !apply {
        let origin = from.map_or("GitHub por HTTPS".into(), |p| p.display().to_string());
        report.push_str(&format!("Origen · {origin}\nPara verificar SHA-256 e instalar, añade --aplicar. No se ejecutarán los programas ni se configurará otro agente."));
    }
    ensure!(errors.is_empty(), "{report}\n{}", errors.join("\n"));
    Ok(report.trim_end().into())
}
