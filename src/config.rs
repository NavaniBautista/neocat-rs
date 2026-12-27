use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    env, fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, clap::ValueEnum, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Motor {
    #[default]
    Auto,
    Servidor,
    Gguf,
    Nvidia,
}
impl Motor {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Local",
            Self::Servidor => "Servidor local",
            Self::Gguf => "GGUF local",
            Self::Nvidia => "NVIDIA · nube",
        }
    }
    pub fn remote(self) -> bool {
        self == Self::Nvidia
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub permisos: crate::access::Profile,
    pub modelo: Model,
    pub nvidia: Gateway,
    pub voz: Voice,
    pub ui: Display,
    pub gentleman: Gentleman,
    pub web: Web,
    pub mcp: BTreeMap<String, Mcp>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Internet {
    Apagado,
    #[default]
    Pregunta,
    Automatico,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Automation {
    Activar,
    Local,
    Apagar,
}

impl Automation {
    pub fn apply(self, c: &mut Config) {
        c.gentleman.automatico = self != Self::Apagar;
        c.gentleman.engram = self == Self::Activar;
        c.web.modo = if self == Self::Activar {
            Internet::Automatico
        } else {
            Internet::Apagado
        };
    }
}

impl Internet {
    pub fn label(self) -> &'static str {
        match self {
            Self::Apagado => "apagada",
            Self::Pregunta => "pregunta",
            Self::Automatico => "auto",
        }
    }
    pub fn select(self, mode: &str) -> Result<Self> {
        Ok(match mode {
            "pregunta" => Self::Pregunta,
            "automatico" | "automático" => Self::Automatico,
            "apagado" => Self::Apagado,
            "cambiar" if self == Self::Pregunta => Self::Automatico,
            "cambiar" => Self::Pregunta,
            _ => anyhow::bail!("Usa pregunta, automatico, apagado o cambiar"),
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Web {
    pub modo: Internet,
    pub dominios: Vec<String>,
    pub bin_curl: PathBuf,
}
impl Default for Web {
    fn default() -> Self {
        Self {
            modo: Internet::Pregunta,
            bin_curl: "curl".into(),
            dominios: [
                "doc.rust-lang.org",
                "docs.rs",
                "crates.io",
                "developer.mozilla.org",
                "learn.microsoft.com",
                "support.microsoft.com",
                "ubuntu.com",
                "manpages.ubuntu.com",
                "docs.github.com",
                "api.github.com",
                "www.rust-lang.org",
                "rust-lang.org",
                "blog.rust-lang.org",
                "go.dev",
                "nodejs.org",
                "en.wikipedia.org",
                "es.wikipedia.org",
                "github.com",
                "raw.githubusercontent.com",
                "hackage.haskell.org",
                "docs.python.org",
                "modelcontextprotocol.io",
                "lite.duckduckgo.com",
            ]
            .map(str::to_owned)
            .to_vec(),
        }
    }
}
impl Web {
    pub fn check_domain(domain: &str) -> Result<()> {
        ensure!(
            domain.len() <= 253
                && domain.contains('.')
                && domain.split('.').all(|s| (1..=63).contains(&s.len())
                    && !s.starts_with('-')
                    && !s.ends_with('-')
                    && s.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
                && ![".local", ".localhost", ".internal", ".home.arpa"]
                    .iter()
                    .any(|suffix| domain.ends_with(suffix))
                && reqwest::Url::parse(&format!("https://{domain}/"))?.domain() == Some(domain),
            "Escribe solo el dominio público en minúsculas, por ejemplo docs.rs."
        );
        Ok(())
    }

    pub fn report(&self) -> String {
        format!(
            "Web · {}\n\n/internet pregunta    Pido permiso para cada consulta.\n/internet automatico  Consulto los sitios elegidos con tus palabras. Si el modelo agrega datos, te pregunto.\n/internet apagado     Desactivo la herramienta web.\n\n/internet permitir docs.rs\n/internet bloquear docs.rs\n\nDominios permitidos en esta carpeta\n{}\n\nEsta preferencia solo controla las lecturas web. NVIDIA, MCP y los programas que autorices tienen sus propios permisos.",
            self.modo.label(),
            self.dominios.join(", ")
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Model {
    pub motor: Motor,
    pub nombre: String,
    pub url: String,
    pub binario: PathBuf,
    pub pesos: PathBuf,
    pub pensar: bool,
    pub max_tokens: u32,
    pub espera_seg: u64,
    pub limite_pasos: usize,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            motor: Motor::Auto,
            nombre: "qwen3.6".into(),
            url: "http://127.0.0.1:8080/v1".into(),
            binario: if cfg!(windows) {
                "llama-completion.exe"
            } else {
                "~/.local/opt/llama.cpp/current/llama-completion"
            }
            .into(),
            pesos: "~/models/qwen3.6-35b-a3b-mtp/Qwen3.6-35B-A3B-UD-Q4_K_M.gguf".into(),
            pensar: false,
            max_tokens: 4096,
            espera_seg: 420,
            limite_pasos: 12,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gateway {
    pub nombre: String,
    pub url: String,
    pub usar_archivo_local: bool,
}
impl Default for Gateway {
    fn default() -> Self {
        Self {
            nombre: "nvidia/nemotron-3-ultra-550b-a55b".into(),
            url: "http://127.0.0.1:4000/v1".into(),
            usar_archivo_local: cfg!(unix),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Voice {
    pub modelo: PathBuf,
    pub rapido: PathBuf,
    pub vad: PathBuf,
    pub fuente: String,
    pub backend: String,
    pub canales: u16,
    pub canal: u16,
    pub segundos: u64,
    pub parciales: bool,
    pub enviar: bool,
}
impl Default for Voice {
    fn default() -> Self {
        Self {
            modelo: "~/models/whisper/ggml-large-v3-turbo-q5_0.bin".into(),
            rapido: "~/models/whisper/ggml-base-q5_1.bin".into(),
            vad: "~/models/whisper/ggml-silero-v6.2.0.bin".into(),
            fuente: "default".into(),
            backend: "auto".into(),
            canales: 1,
            canal: 1,
            segundos: 60,
            parciales: true,
            enviar: false,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Display {
    pub reduced_motion: bool,
    pub sin_raton: bool,
    pub campana: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gentleman {
    pub automatico: bool,
    pub engram: bool,
    pub datos_engram: Option<PathBuf>,
    pub skills: Vec<PathBuf>,
    pub bin_engram: PathBuf,
    pub bin_gga: PathBuf,
    pub bin_gentle: PathBuf,
}
impl Default for Gentleman {
    fn default() -> Self {
        Self {
            automatico: false,
            engram: false,
            datos_engram: None,
            skills: vec!["~/.agents/skills".into(), "~/.config/neo/skills".into()],
            bin_engram: "engram".into(),
            bin_gga: "gga".into(),
            bin_gentle: "gentle-ai".into(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mcp {
    pub programa: PathBuf,
    #[serde(default)]
    pub argumentos: Vec<String>,
    #[serde(default)]
    pub variables: Vec<String>,
    pub herramientas: Vec<String>,
}

pub fn home() -> PathBuf {
    env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .map(PathBuf::from)
        .unwrap_or_default()
}
pub fn expand(path: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(p) => home().join(p),
        Err(_) => path.to_owned(),
    }
}
pub fn executable(path: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let path = expand(path);
    #[cfg(windows)]
    let path = match path.extension() {
        None => path.with_extension("exe"),
        Some(ext) if ext.eq_ignore_ascii_case("exe") => path,
        _ => return None,
    };
    #[cfg(windows)]
    let valid = |p: &Path| p.is_file();
    #[cfg(unix)]
    let valid = |p: &Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if path.is_absolute() {
        return valid(&path).then_some(path);
    }
    if path.components().count() != 1 {
        return None;
    }
    env::split_paths(&env::var_os("PATH")?)
        .filter(|p| p.is_absolute())
        .map(|p| p.join(&path))
        .find(|p| valid(p))
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub config: PathBuf,
    pub state: PathBuf,
}
impl Paths {
    pub fn discover() -> Result<Self> {
        if let Some(p) = env::var_os("NEO_HOME") {
            let root = PathBuf::from(p);
            ensure!(root.is_absolute(), "NEO_HOME necesita una ruta absoluta");
            return Ok(Self {
                config: root.join("neo.toml"),
                state: root.join("datos"),
            });
        }
        if cfg!(windows) {
            let root = env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .context("Configura LOCALAPPDATA o NEO_HOME")?
                .join("NeoCat");
            return Ok(Self {
                config: root.join("neo.toml"),
                state: root.join("datos"),
            });
        }
        ensure!(home().is_absolute(), "Configura HOME o NEO_HOME");
        let xdg = |k: &str, d: &str| {
            env::var_os(k)
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .unwrap_or_else(|| home().join(d))
        };
        Ok(Self {
            config: xdg("XDG_CONFIG_HOME", ".config").join("neo/neo.toml"),
            state: xdg("XDG_STATE_HOME", ".local/state").join("neo"),
        })
    }
    pub fn load(&self) -> Result<Config> {
        let mut cfg = match fs::read_to_string(&self.config) {
            Ok(s) => toml::from_str::<Config>(&s)
                .with_context(|| format!("Revisa {}", self.config.display()))?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Config::default(),
            Err(e) => return Err(e.into()),
        };
        cfg.validate()?;
        crate::install::resolve(self, &mut cfg.gentleman);
        Ok(cfg)
    }
    pub fn install(&self, apply: bool) -> Result<String> {
        self.install_config(apply, &Config::default())
    }
    pub fn install_config(&self, apply: bool, cfg: &Config) -> Result<String> {
        let file = &self.config;
        if file.try_exists()? {
            return Ok(format!("Conservo tu configuración en {}", file.display()));
        }
        if !apply {
            return Ok(format!(
                "Crearía {} para tu cuenta. Usa neo instalar --aplicar para escribirlo.",
                file.display()
            ));
        }
        crate::store::private_dir(file.parent().context("Falta la carpeta de configuración")?)?;
        crate::store::create_private(file, toml::to_string_pretty(cfg)?.as_bytes())?;
        Ok(format!("Configuración creada en {}", file.display()))
    }
}
impl Config {
    pub fn model_name(&self) -> &str {
        if self.modelo.motor.remote() {
            &self.nvidia.nombre
        } else {
            &self.modelo.nombre
        }
    }
    pub fn validate(&self) -> Result<()> {
        for url in [&self.modelo.url, &self.nvidia.url] {
            let u = reqwest::Url::parse(url)?;
            ensure!(
                u.scheme() == "http"
                    && matches!(u.host_str(), Some("127.0.0.1" | "[::1]" | "localhost"))
                    && u.username().is_empty()
                    && u.password().is_none()
                    && u.query().is_none()
                    && u.fragment().is_none(),
                "La URL debe ser de bucle local, por ejemplo http://127.0.0.1:8080/v1"
            );
        }
        let m = &self.modelo;
        for domain in &self.web.dominios {
            Web::check_domain(domain)?;
        }
        ensure!(
            (1..=32).contains(&m.limite_pasos)
                && (64..=32768).contains(&m.max_tokens)
                && (1..=3600).contains(&m.espera_seg),
            "Revisa los límites de modelo en neo.toml"
        );
        let v = &self.voz;
        ensure!(
            (1..=32).contains(&v.canales) && (1..=v.canales).contains(&v.canal),
            "El canal de voz se cuenta desde 1 y no puede superar canales"
        );
        ensure!(
            matches!(v.backend.as_str(), "auto" | "pulse" | "alsa" | "dshow")
                && (1..=600).contains(&v.segundos),
            "Revisa el backend de audio y la duración (1 a 600 s)"
        );
        for (name, server) in &self.mcp {
            ensure!(
                !name.is_empty()
                    && name
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')),
                "Nombre de servidor MCP inválido"
            );
            ensure!(
                server
                    .variables
                    .iter()
                    .all(|s| !s.is_empty()
                        && s.chars().all(|c| c == '_' || c.is_ascii_alphanumeric())),
                "Variable MCP inválida"
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ajustes_seguros() {
        let mut c = Config::default();
        assert!(!c.voz.enviar && !c.modelo.motor.remote() && !c.gentleman.engram);
        for s in [
            "http://localhost.example",
            "https://example.com",
            "http://127.0.0.1@otro",
            "http://localhost:8080/?token=p",
        ] {
            c.modelo.url = s.to_string();
            assert!(c.validate().is_err());
        }
        c.modelo.url = "http://[::1]:8080/v1".into();
        assert!(c.validate().is_ok());
        c.voz.canal = 0;
        assert!(c.validate().is_err());
    }
}
