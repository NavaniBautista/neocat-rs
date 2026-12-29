//! Optional, versioned tools under Neo's own data directory.
//! Verify each artifact before extracting it and never edit shell or agent settings.
use crate::{
    config::{Gentleman, Paths, executable},
    process,
    store::{private_dir, unique},
};
use anyhow::{Context, Result, ensure};
#[cfg(unix)]
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    fs::{self, DirBuilder},
    path::{Path, PathBuf},
};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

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
    fn binary(&self) -> String {
        format!("{}{}", self.name, std::env::consts::EXE_SUFFIX)
    }
    fn program(&self, paths: &Paths) -> PathBuf {
        self.folder(paths).join("bin").join(self.binary())
    }
    fn artifact(&self, linux_x64: &'static str) -> Result<(String, &'static str)> {
        let (suffix, hash) = match (std::env::consts::OS, std::env::consts::ARCH, self.name) {
            ("linux", "x86_64", _) => ("linux_amd64.tar.gz", linux_x64),
            ("linux", "aarch64", "engram") => (
                "linux_arm64.tar.gz",
                "dd22b881e94f06285081b69ee9ea4d9f3a4655d23353b3879de614cbf1b2c68a",
            ),
            ("linux", "aarch64", "gentle-ai") => (
                "linux_arm64.tar.gz",
                "6adfd3f4e85d880389df70f5ec230519d222f5bde8d94947890f523264f81a58",
            ),
            ("windows", "x86_64", "engram") => (
                "windows_amd64.zip",
                "0501c0cb652da3db99ce29ca4064651641e1b8e58473f7aaab95bdf1bcad9765",
            ),
            ("windows", "aarch64", "engram") => (
                "windows_arm64.zip",
                "71b8eaa68209bb8023eb363833645e6a8acd1bbde0571f77971cffd2d151af2d",
            ),
            _ => anyhow::bail!(
                "No hay paquete fijado de {} para este sistema. Puedes indicar una ruta en neo.toml.",
                self.name
            ),
        };
        Ok((format!("{}_{}_{suffix}", self.name, self.version), hash))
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

/// The portable ZIP has a sibling directory of original, pinned packages.
/// Never discover packages in an unrelated project's working directory.
pub fn bundled() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join("paquetes-neo");
    dir.symlink_metadata().ok()?.is_dir().then_some(dir)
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
            "--retry",
            "3",
            "--retry-max-time",
            "20",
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
    let name = dest.file_name().context("Falta el nombre de la descarga")?;
    #[cfg(unix)]
    let mut sha = process::command(Path::new("sha256sum"), parent)?;
    #[cfg(unix)]
    sha.arg("--").arg(name);
    #[cfg(windows)]
    let mut sha = process::command(Path::new("certutil.exe"), parent)?;
    #[cfg(windows)]
    sha.arg("-hashfile").arg(name).arg("SHA256");
    let result = process::capture(sha, 30, 2048).await?;
    let matches = if cfg!(windows) {
        result
            .stdout
            .lines()
            .any(|line| line.trim().replace(' ', "").eq_ignore_ascii_case(digest))
    } else {
        result.stdout.split_whitespace().next() == Some(digest)
    };
    ensure!(
        result.status.success() && matches,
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
    #[cfg(unix)]
    DirBuilder::new().mode(0o700).create(&tmp)?;
    #[cfg(windows)]
    DirBuilder::new().create(&tmp)?;
    let work = Staging(tmp);
    let bin = work.0.join("bin");
    private_dir(&bin)?;
    let name = tool.name;
    let v = tool.version;
    if let Some(hash) = tool.archive {
        let (file, hash) = tool.artifact(hash)?;
        let url = format!(
            "https://github.com/Gentleman-Programming/{name}/releases/download/v{v}/{file}"
        );
        let archive = work.0.join(&file);
        fetch(from, &file, &url, &archive, hash).await?;
        let mut tar = process::command(Path::new("tar"), &bin)?;
        #[cfg(windows)]
        tar.arg("-xf").arg(&archive).arg(tool.binary());
        #[cfg(unix)]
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
    let program = bin.join(tool.binary());
    ensure!(
        program.symlink_metadata()?.is_file(),
        "Falta el ejecutable {name}"
    );
    #[cfg(unix)]
    {
        fs::set_permissions(program, fs::Permissions::from_mode(0o700))?;
        renameat_with(CWD, &work.0, CWD, &target, RenameFlags::NOREPLACE)?;
    }
    #[cfg(windows)]
    {
        ensure!(
            !target.try_exists()?,
            "La carpeta de instalación ya existe."
        );
        fs::rename(&work.0, &target)?;
    }
    Ok(())
}
pub async fn install(
    paths: &Paths,
    group: Package,
    apply: bool,
    from: Option<&Path>,
) -> Result<String> {
    let items: &[Tool] = match group {
        Package::Todos if cfg!(windows) => &[ENGRAM],
        Package::Todos => &[ENGRAM, GENTLE, GGA],
        Package::GentleAi | Package::Gga if cfg!(windows) => anyhow::bail!(
            "Esta versión de Gentle AI y GGA requiere Linux o WSL. En Windows puedes instalar Engram."
        ),
        Package::Gga => &[GGA],
        Package::Engram => &[ENGRAM],
        Package::GentleAi => &[GENTLE],
    };
    let mut report = String::new();
    if cfg!(windows) && matches!(group, Package::Todos) {
        report.push_str("Windows · Instalo Engram. Gentle AI y GGA están disponibles desde WSL.\n");
    }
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

fn retry_marker(paths: &Paths) -> PathBuf {
    paths
        .state
        .join("herramientas")
        .join("reintentar-automatico")
}

/// A fresh config opts in to the three features. An existing file always wins,
/// including any comments, custom program paths and explicit offline choices.
pub async fn automatic(paths: &Paths, apply: bool, from: Option<&Path>) -> Result<String> {
    let mut cfg = crate::config::Config::default();
    crate::config::Automation::Activar.apply(&mut cfg);
    let existing = paths.config.try_exists()?;
    let plan = if existing {
        "Conservo tus preferencias. Usa neo automatico activar para habilitar planes, Engram y web en una carpeta."
    } else {
        "Seguimiento automático · planes locales, resumen de actividad en Engram y lecturas web en dominios permitidos. En el chat, F8 activa los permisos de la sesión."
    };
    let config = paths.install_config(apply, &cfg)?.replace(
        "neo instalar --aplicar",
        "neo instalar --automatico --aplicar",
    );
    let report = format!("{plan}\n{config}");
    let installed = install(paths, Package::Todos, apply, from).await;
    if apply {
        let retry = retry_marker(paths);
        if installed.is_err() && from.is_none() && !existing {
            private_dir(retry.parent().unwrap())?;
            if !retry.try_exists()? {
                crate::store::create_private(&retry, b"1")?;
            }
            return installed.with_context(|| format!("{report}\nEl próximo inicio interactivo local con web automática reintentará la instalación una vez"));
        }
        if installed.is_ok() || from.is_some() {
            let _ = fs::remove_file(retry);
        }
    }
    installed
        .map(|summary| format!("{report}\n{summary}"))
        .with_context(|| report)
}

/// Only retry a previously requested installation, never on a query, script,
/// review, remote turn or demo. Atomic removal gives one launch the retry.
pub async fn resume(paths: &Paths, cfg: &mut crate::config::Config) -> Result<()> {
    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal()
        || !std::io::stdout().is_terminal()
        || cfg.modelo.motor.remote()
        || cfg.modelo.blocked().is_some()
        || !cfg.gentleman.automatico
        || !cfg.gentleman.engram
        || !cfg.web.modo.automatic()
        || fs::remove_file(retry_marker(paths)).is_err()
    {
        return Ok(());
    }
    eprintln!("Neo · Reintento la instalación solicitada de Gentleman y verifico las descargas.");
    let source = bundled();
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(60),
        install(paths, Package::Todos, true, source.as_deref()),
    )
    .await;
    match result {
        Ok(Ok(report)) => eprintln!("{}", crate::store::clean(&report)),
        Ok(Err(e)) => eprintln!("Neo · {}", crate::store::clean(&format!("{e:#}"))),
        Err(_) => eprintln!(
            "Neo · La descarga tardó más de un minuto. Continúo con las herramientas disponibles."
        ),
    }
    resolve(paths, &mut cfg.gentleman);
    Ok(())
}
