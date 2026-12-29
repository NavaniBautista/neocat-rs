use crate::store::{Change, cut};
use anyhow::{Context, Result, bail, ensure};
use std::path::{Component, Path, PathBuf};

#[cfg(target_os = "linux")]
#[path = "workspace/linux.rs"]
mod platform;
#[cfg(windows)]
#[path = "workspace/windows.rs"]
mod platform;
pub use platform::Workspace;

const MAX_BYTES: usize = 256 * 1024;
const MAX_DIFF: usize = 64 * 1024;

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
    /// Narrow opt-in for local source and documentation changes. Removal,
    /// configuration, startup scripts and instructions need a separate decision.
    pub(crate) fn routine_edit(&self) -> bool {
        let Some(after) = &self.after else {
            return false;
        };
        if after.trim().is_empty()
            || self
                .before
                .as_ref()
                .is_some_and(|s| s.len() > 512 && after.len() * 2 < s.len())
        {
            return false;
        }
        let path = self.path.to_ascii_lowercase();
        if path.split(['/', '\\']).any(|part| {
            (part.starts_with('.') && part != ".")
                || part.starts_with("settings.")
                || part.starts_with("config.")
                || part.contains(".config.")
                || matches!(
                    part,
                    "bin"
                        | "config"
                        | "hooks"
                        | "scripts"
                        | "startup"
                        | "agents.md"
                        | "agents.override.md"
                        | "claude.md"
                        | "gemini.md"
                        | "copilot-instructions.md"
                        | "skill.md"
                        | "cmakelists.txt"
                        | "requirements.txt"
                        | "build.rs"
                        | "setup.py"
                )
                || [
                    "credential",
                    "token",
                    "secret",
                    "password",
                    "passwd",
                    "private_key",
                    "apikey",
                    "api_key",
                ]
                .iter()
                .any(|p| part.contains(p))
        }) {
            return false;
        }
        const SOURCE: &[&str] = &[
            "rs", "py", "ts", "tsx", "js", "jsx", "html", "css", "vue", "svelte", "c", "h", "cpp",
            "hpp", "cs", "go", "java", "kt", "swift", "jl", "hs", "lean", "tex", "md", "txt",
            "rst",
        ];
        Path::new(&path)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| SOURCE.contains(&ext))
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

// Windows also recognizes alternate streams, DOS device names and short
// (8.3) aliases. None of these can be used to bypass the protected names.
#[cfg(any(windows, test))]
fn windows_name(s: &str) -> bool {
    if s.ends_with([' ', '.']) || s.contains([':', '~', '<', '>', '"', '|', '?', '*']) {
        return false;
    }
    let base = s
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_lowercase();
    if matches!(
        base.as_str(),
        "con" | "prn" | "aux" | "nul" | "conin$" | "conout$"
    ) {
        return false;
    }
    !["com", "lpt"].iter().any(|prefix| {
        base.strip_prefix(prefix)
            .is_some_and(|suffix| suffix.chars().count() == 1 && "0123456789¹²³".contains(suffix))
    })
}

fn allowed(s: &str) -> bool {
    #[cfg(windows)]
    if !windows_name(s) {
        return false;
    }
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
        !path.is_empty() && path.len() <= 1024 && path.split(['/', '\\']).count() < 64,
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
        dir || (!path.ends_with(['/', '\\']) && p.file_name().is_some()),
        "Falta el nombre del archivo"
    );
    Ok(p)
}
impl Workspace {
    pub fn read(&self, path: &str) -> Result<String> {
        self.get(path)?
            .context("No encuentro el archivo en este proyecto")
    }
    pub fn lines(&self, path: &str, start: usize, count: usize) -> Result<String> {
        self.lines_with_limit(path, start, count, 12000)
    }
    pub(crate) fn lines_with_limit(
        &self,
        path: &str,
        start: usize,
        count: usize,
        bytes: usize,
    ) -> Result<String> {
        let data = self.read(path)?;
        let mut result = String::new();
        let max_lines = if bytes > 12000 { 1600 } else { 400 };
        let mut rows = data
            .lines()
            .enumerate()
            .skip(start.saturating_sub(1))
            .take(count.max(1))
            .enumerate()
            .peekable();
        while let Some((offset, (i, line))) = rows.next() {
            let prefix = format!("{} | ", i + 1);
            let reserve = if rows.peek().is_some() { 64 } else { 0 };
            if offset == max_lines || result.len() + prefix.len() + line.len() + 1 + reserve > bytes
            {
                // Retrying the same oversized line would never advance.
                if result.is_empty() {
                    let end = "… [línea recortada por longitud]\n";
                    result.push_str(&prefix);
                    result.push_str(cut(
                        line,
                        bytes.saturating_sub(prefix.len() + end.len() + reserve),
                    ));
                    result.push_str(end);
                    break;
                }
                result.push_str(&format!("… continúa la lectura con inicio={}", i + 1));
                break;
            }
            result.push_str(&prefix);
            result.push_str(line);
            result.push('\n');
        }
        Ok(result)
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
            Err(e) if platform::missing(&e) => {}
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

#[cfg(test)]
mod tests {
    use super::windows_name;
    #[test]
    fn las_ediciones_habituales_excluyen_borrados_y_configuracion() {
        let mut p = super::proposal("src/lib.rs", None, "código".into()).unwrap();
        assert!(p.routine_edit());
        for file in [
            "build.rs",
            "Cargo.toml",
            "config/mod.rs",
            "scripts/actualizar.py",
            "bin/neo",
            "clave_api_key.txt",
            "AGENTS.md",
            r"docs\AGENTS.md",
            r"config\opciones.py",
            "docs/AGENTS.override.md",
            "GEMINI.md",
            "copilot-instructions.md",
            "VITE.CONFIG.JS",
            "tarea.sh",
            "requirements.txt",
        ] {
            p.path = file.into();
            assert!(!p.routine_edit(), "{file}");
        }
        p.path = "docs/prueba.md".into();
        assert!(p.routine_edit());
        p.before = Some("dato".repeat(200));
        assert!(!p.routine_edit());
        p.after = None;
        assert!(!p.routine_edit());
    }
    #[test]
    fn rechaza_alias_y_dispositivos_de_windows() {
        for name in [
            "notes.txt:otra",
            "file.",
            "FILE ",
            "ENV~1",
            "nUL.txt",
            "CON",
            "COM1.log",
            "LPT².md",
            "CONIN$",
        ] {
            assert!(!windows_name(name), "{name}");
        }
        for name in [
            "comida.txt",
            "consola",
            "archivo con espacios",
            "texto-ñ.rs",
            ".gitignore",
        ] {
            assert!(windows_name(name), "{name}");
        }
    }
}
