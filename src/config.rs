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

/// Machine preference, independent of the project's journal and the model
/// picker. A local server can start a large model on the first HTTP request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocalMode {
    #[default]
    Normal,
    Pausa,
    Cpu,
    Hibrido,
}

impl LocalMode {
    pub fn blocked(self, motor: Motor) -> Option<&'static str> {
        match (self, motor) {
            (_, Motor::Nvidia) | (Self::Normal, _) => None,
            (Self::Pausa, _) => Some(
                "Los modelos locales están en pausa. Revisa modelo.modo_local en neo.toml. Para usar la nube, elige NVIDIA y autoriza cada envío.",
            ),
            (Self::Cpu, Motor::Servidor) => {
                Some("El modo CPU evita el servidor local. Elige GGUF o Auto para usar la CPU.")
            }
            (Self::Hibrido, Motor::Servidor) => Some(
                "El modo híbrido omite el servidor local. Elige Auto para GPU y RAM o GGUF para CPU.",
            ),
            _ => None,
        }
    }

    pub fn route(self, motor: Motor) -> Result<Motor> {
        if let Some(reason) = self.blocked(motor) {
            anyhow::bail!(reason);
        }
        Ok(
            if matches!(self, Self::Cpu | Self::Hibrido) && motor == Motor::Auto {
                Motor::Gguf
            } else {
                motor
            },
        )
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
    Directo,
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
        c.web.modo = match self {
            Self::Activar if c.web.modo == Internet::Directo => Internet::Directo,
            Self::Activar => Internet::Automatico,
            Self::Local | Self::Apagar => Internet::Apagado,
        };
    }
}

impl Internet {
    pub fn automatic(self) -> bool {
        matches!(self, Self::Automatico | Self::Directo)
    }

    pub fn asks(self, generated: bool) -> bool {
        self == Self::Pregunta || (self == Self::Automatico && generated)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Apagado => "apagada",
            Self::Pregunta => "pregunta",
            Self::Automatico => "auto",
            Self::Directo => "directa",
        }
    }
    pub fn select(self, mode: &str) -> Result<Self> {
        Ok(match mode {
            "pregunta" => Self::Pregunta,
            "automatico" | "automático" => Self::Automatico,
            "directo" => Self::Directo,
            "apagado" => Self::Apagado,
            "cambiar" if self == Self::Pregunta => Self::Automatico,
            "cambiar" => Self::Pregunta,
            _ => anyhow::bail!("Usa pregunta, automatico, directo, apagado o cambiar"),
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
        let details = match self.modo {
            Internet::Directo => {
                "Busco sin pedir permiso en los sitios permitidos, incluso si el modelo añade términos. Con el modelo en pausa o NVIDIA, escribe «Busca en internet …» para ver resultados sin usar un modelo."
            }
            Internet::Automatico => {
                "Si el modelo agrega datos, te pregunto salvo que actives F8 en el chat."
            }
            Internet::Pregunta => "En modo manual te pregunto antes de cada lectura.",
            Internet::Apagado => "Las consultas web están desactivadas.",
        };
        format!(
            "Web · {}\n{details}\n\n/internet pregunta    Pedir permiso\n/internet automatico  Usar tus palabras\n/internet directo     Buscar sin preguntar\n/internet apagado     Apagar la web\n\n/internet permitir ejemplo.org\n/internet bloquear ejemplo.org\n\nDominios permitidos en esta carpeta\n{}\n\nEsta preferencia controla las lecturas web. NVIDIA, MCP y los programas que autorices tienen sus propios permisos.",
            self.modo.label(),
            self.dominios.join(", ")
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Model {
    pub motor: Motor,
    pub modo_local: LocalMode,
    pub nombre: String,
    pub url: String,
    pub binario: PathBuf,
    /// Optional CUDA-enabled llama-completion for hybrid mode. Keep the
    /// regular executable and tokenizer separate for CPU-only operation.
    pub binario_gpu: Option<PathBuf>,
    pub pesos: PathBuf,
    pub pensar: bool,
    /// Total input and output window of the chosen model, in tokens.
    pub contexto: u32,
    /// Optional llama-tokenize from the same local installation as the GGUF.
    pub tokenizador: Option<PathBuf>,
    /// Only affects the standalone llama-completion process.
    pub ahorrar_memoria: bool,
    pub hilos_maximos: Option<usize>,
    pub max_tokens: u32,
    pub espera_seg: u64,
    pub limite_pasos: usize,
}
impl Default for Model {
    fn default() -> Self {
        Self {
            motor: Motor::Auto,
            modo_local: LocalMode::Normal,
            nombre: "qwen3.6".into(),
            binario_gpu: None,
            url: "http://127.0.0.1:8080/v1".into(),
            binario: if cfg!(windows) {
                "llama-completion.exe"
            } else {
                "~/.local/opt/llama.cpp/current/llama-completion"
            }
            .into(),
            pesos: "~/models/qwen3.6-35b-a3b-mtp/Qwen3.6-35B-A3B-UD-Q4_K_M.gguf".into(),
            pensar: false,
            contexto: 32768,
            tokenizador: None,
            ahorrar_memoria: false,
            hilos_maximos: None,
            max_tokens: 4096,
            espera_seg: 420,
            limite_pasos: 12,
        }
    }
}
impl Model {
    /// Use a readable label in the terminal. The server still receives the
    /// exact configured model ID, even when another engine is selected.
    pub fn display_name(&self) -> &str {
        match self.nombre.trim() {
            "" => "Modelo local",
            name if name.eq_ignore_ascii_case("qwen3.6") => "Qwen 3.6",
            name => name,
        }
    }

    pub fn blocked(&self) -> Option<&'static str> {
        self.modo_local.blocked(self.motor)
    }

    pub fn cpu_only(&self) -> bool {
        matches!(
            (self.modo_local, self.motor),
            (LocalMode::Cpu, Motor::Auto | Motor::Gguf) | (LocalMode::Hibrido, Motor::Gguf)
        )
    }

    pub fn hybrid(&self) -> bool {
        self.modo_local == LocalMode::Hibrido && self.motor == Motor::Auto
    }

    pub(crate) fn gpu_program(&self) -> &Path {
        self.binario_gpu.as_deref().unwrap_or(&self.binario)
    }

    // Keep the user's normal settings intact when switching models with F2.
    pub fn window(&self) -> u32 {
        if self.cpu_only() {
            self.contexto.min(8192)
        } else if self.hybrid() {
            self.contexto.min(16384)
        } else {
            self.contexto
        }
    }

    pub fn output_limit(&self) -> u32 {
        if self.cpu_only() {
            self.max_tokens.min(2048)
        } else if self.hybrid() {
            self.max_tokens.min(4096)
        } else {
            self.max_tokens
        }
    }

    pub fn step_limit(&self) -> usize {
        if self.cpu_only() {
            self.limite_pasos.min(6)
        } else if self.hybrid() {
            self.limite_pasos.min(8)
        } else {
            self.limite_pasos
        }
    }

    // Match the batch limit in llama-completion to available CPU affinity.
    pub(crate) fn gguf_threads(&self) -> usize {
        let cpus = std::thread::available_parallelism().map_or(1, usize::from);
        let max = if self.cpu_only() {
            2
        } else if self.hybrid() {
            4
        } else {
            12
        };
        self.hilos_maximos.unwrap_or(max).min(cpus).clamp(1, max)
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
    pub auto_ediciones: bool,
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
    /// Applied only when opening a local chat, after folder preferences.
    pub fn starts_with_edits(&self) -> bool {
        self.ui.auto_ediciones
            && self.gentleman.automatico
            && self.permisos.edits()
            && self.modelo.blocked().is_none()
            && !self.modelo.motor.remote()
    }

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
        ensure!(
            m.hilos_maximos != Some(0),
            "Indica al menos un hilo en modelo.hilos_maximos."
        );
        for domain in &self.web.dominios {
            Web::check_domain(domain)?;
        }
        ensure!(
            (1..=32).contains(&m.limite_pasos)
                && (64..=32768).contains(&m.max_tokens)
                && (1..=3600).contains(&m.espera_seg),
            "Revisa los límites de modelo en neo.toml"
        );
        ensure!(
            (4096..=262144).contains(&m.contexto) && m.contexto >= m.max_tokens + 2048,
            "Usa modelo.contexto entre 4096 y 262144 tokens y reserva por lo menos 2048 más que max_tokens para la entrada."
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
        assert!(
            !c.voz.enviar
                && !c.modelo.motor.remote()
                && !c.gentleman.engram
                && !c.ui.auto_ediciones
        );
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
