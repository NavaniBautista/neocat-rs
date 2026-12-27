use crate::{
    config::executable,
    store::{clean, cut},
};
use anyhow::{Context, Result, ensure};
#[cfg(unix)]
use rustix::process::{Pid, Signal, kill_process_group};
use std::{
    env,
    path::Path,
    process::{ExitStatus, Stdio},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::{Child, Command},
};

/// Commands run as the user. This limits inherited secrets but is not a sandbox.
pub fn command(program: &Path, cwd: &Path) -> Result<Command> {
    let path = executable(program)
        .with_context(|| format!("No encuentro {}. Revisa neo doctor.", program.display()))?;
    let mut cmd = Command::new(&path);
    cmd.current_dir(cwd)
        .env_clear()
        .env("NO_COLOR", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(unix)]
    cmd.process_group(0);
    #[cfg(windows)]
    for name in [
        "SystemRoot",
        "USERPROFILE",
        "USERNAME",
        "LOCALAPPDATA",
        "APPDATA",
        "TEMP",
        "TMP",
        "COMSPEC",
        "PATHEXT",
        "ProgramFiles",
        "ProgramFiles(x86)",
        "ProgramData",
        "HOMEDRIVE",
        "HOMEPATH",
    ] {
        if let Some(value) = env::var_os(name) {
            cmd.env(name, value);
        }
    }
    for name in [
        "HOME",
        "USER",
        "PATH",
        "LANG",
        "LC_ALL",
        "TERM",
        "CARGO_HOME",
        "RUSTUP_HOME",
        "XDG_RUNTIME_DIR",
        "XDG_CONFIG_HOME",
        "XDG_DATA_HOME",
        "XDG_CACHE_HOME",
        "PULSE_SERVER",
        "LD_LIBRARY_PATH",
        "CUDA_VISIBLE_DEVICES",
    ] {
        if let Some(v) = env::var_os(name) {
            cmd.env(name, v);
        }
    }
    #[cfg(target_os = "linux")]
    if path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        && crate::access::in_wsl()
        && let Some(interop) = env::var_os("WSL_INTEROP")
    {
        cmd.env("WSL_INTEROP", interop);
    }
    Ok(cmd)
}
pub struct Group(pub Child);
#[cfg(unix)]
impl Drop for Group {
    fn drop(&mut self) {
        if let Some(pid) = self
            .0
            .id()
            .and_then(|p| Pid::from_raw(p as i32))
            .filter(|p| !p.is_init())
        {
            let _ = kill_process_group(pid, Signal::KILL);
        }
    }
}
pub struct Capture {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}
/// Drop SGR sequences (including resets on a line of their own) emitted by
/// programs that ignore NO_COLOR. Keep the raw content available for protocols.
pub fn plain(text: &str) -> String {
    let mut parts = text.split("\x1b[");
    let mut out = String::from(parts.next().unwrap_or_default());
    for part in parts {
        let tail = part.trim_start_matches(|c: char| c.is_ascii_digit() || c == ';' || c == ':');
        if let Some(tail) = tail.strip_prefix('m') {
            out.push_str(tail);
        } else {
            out.push('[');
            out.push_str(part);
        }
    }
    clean(&out)
}
impl Capture {
    pub fn summary(&self) -> String {
        let mut result = format!(
            "Salida · {}\n{}",
            self.status.code().unwrap_or(-1),
            self.stdout
        );
        if !self.stderr.trim().is_empty() {
            result.push_str(&format!("\nDiagnóstico\n{}", self.stderr))
        }
        plain(cut(&result, 24000))
    }
}
async fn collect(mut r: impl AsyncRead + Unpin, limit: usize) -> Result<String> {
    let mut buf = [0u8; 8192];
    let mut bytes = Vec::new();
    let mut overflow = false;
    loop {
        let n = r.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        let take = n.min(limit.saturating_sub(bytes.len()));
        bytes.extend_from_slice(&buf[..take]);
        overflow |= n > take;
    }
    let mut s = String::from_utf8_lossy(&bytes).into_owned();
    if overflow {
        s.push_str("\n… salida recortada");
    }
    Ok(s)
}
pub async fn capture(mut cmd: Command, seconds: u64, limit: usize) -> Result<Capture> {
    let mut group = Group(cmd.spawn().context("No pude iniciar el proceso")?);
    let out = group.0.stdout.take().context("Falta salida del proceso")?;
    let err = group
        .0
        .stderr
        .take()
        .context("Falta diagnóstico del proceso")?;
    tokio::time::timeout(Duration::from_secs(seconds), async {
        let (stdout, stderr) =
            tokio::try_join!(collect(out, limit), collect(err, limit.min(12000)))?;
        let status = group.0.wait().await?;
        Ok(Capture {
            status,
            stdout,
            stderr,
        })
    })
    .await
    .with_context(|| format!("Detuve el proceso tras {seconds} s"))?
}
pub fn check_argv(args: &[String]) -> Result<()> {
    ensure!(
        !args.is_empty()
            && !args[0].is_empty()
            && args.len() < 100
            && args.iter().map(String::len).sum::<usize>() < 8000,
        "El comando debe tener programa y argumentos acotados"
    );
    ensure!(
        args.iter()
            .all(|s| clean(s) == *s && !s.contains(['\n', '\t'])),
        "Usa argumentos sin controles ni saltos de línea"
    );
    Ok(())
}
pub fn show_argv(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if !a.is_empty()
                && a.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-._/=:".contains(c))
            {
                a.clone()
            } else {
                format!("'{}'", a.replace('\'', "'\\''"))
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn prepare(args: &[String], cwd: &Path) -> Result<Command> {
    check_argv(args)?;
    let mut c = command(Path::new(&args[0]), cwd)?;
    c.args(&args[1..]);
    Ok(c)
}

pub async fn run(args: &[String], cwd: &Path) -> Result<Capture> {
    capture(prepare(args, cwd)?, 120, 16000).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn texto_de_procesos_sin_color_ni_controles() {
        assert_eq!(
            plain("\x1b[1;32m✅ Listo\x1b[0m\n\x1b[0m\n"),
            "✅ Listo\n\n"
        );
        assert_eq!(plain("hola\x1b[2J"), "hola[2J");
    }
    #[cfg(unix)]
    #[tokio::test]
    async fn no_expande_argumentos() {
        let result = run(
            &["printf".into(), "%s".into(), "$HOME; sin shell".into()],
            Path::new("/tmp"),
        )
        .await
        .unwrap();
        assert_eq!(result.stdout, "$HOME; sin shell");
    }
    #[cfg(unix)]
    #[tokio::test]
    async fn tiempo_y_salida_acotados() {
        let mut c = command(Path::new("sleep"), Path::new("/tmp")).unwrap();
        c.arg("12");
        assert!(capture(c, 1, 100).await.is_err());
        let mut c = command(Path::new("printf"), Path::new("/tmp")).unwrap();
        c.arg("abcdefgh");
        assert!(capture(c, 2, 3).await.unwrap().stdout.starts_with("abc\n…"));
    }
}
