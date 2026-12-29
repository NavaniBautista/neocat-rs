use crate::{
    config::{Config, Mcp, executable, expand},
    process::{self, Group},
    store::{Project, clean, cut},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{ChildStdin, ChildStdout};

/// Only surface the catalog. Load the actual instructions on explicit selection.
pub fn skills(cfg: &Config, p: &Project) -> BTreeMap<String, PathBuf> {
    let mut all = BTreeMap::new();
    let roots = cfg
        .gentleman
        .skills
        .iter()
        .map(|d| expand(d))
        .chain([p.root.join(".agents/skills"), p.root.join("skills")]);
    for root in roots {
        let Ok(folder) = root.canonicalize() else {
            continue;
        };
        if root.starts_with(&p.root) && !folder.starts_with(&p.root) {
            continue;
        }
        let Ok(list) = fs::read_dir(&folder) else {
            continue;
        };
        for dir in list.take(600).flatten() {
            let name = dir.file_name().to_string_lossy().to_string();
            if !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                || name.starts_with('.')
            {
                continue;
            }
            let path = dir.path().join("SKILL.md");
            if let Ok(file) = path.canonicalize()
                && file.starts_with(&folder)
                && file.is_file()
            {
                all.entry(name).or_insert(file);
            }
        }
    }
    all
}
pub fn skill_text(cfg: &Config, p: &Project, name: &str) -> Result<String> {
    let map = skills(cfg, p);
    let f = map
        .get(name)
        .context("Skill no encontrada. Consulta /skills.")?;
    ensure!(f.metadata()?.len() <= 256 * 1024, "SKILL.md supera 256 KiB");
    let s = clean(&fs::read_to_string(f)?);
    ensure!(
        s.len() <= 32000,
        "La skill supera 32 000 bytes. Usa una versión más breve."
    );
    Ok(s)
}
pub fn catalog(cfg: &Config, p: &Project) -> String {
    let map = skills(cfg, p);
    if map.is_empty() {
        return "Sin skills. Agrega <nombre>/SKILL.md a .agents/skills en tu proyecto.".into();
    }
    let mut s = String::from("Elige con /skill nombre para el siguiente turno local.\n");
    for (name, path) in map {
        s.push_str(&format!("\n{name}  ·  {}", path.display()));
    }
    s
}
pub fn inventory(cfg: &Config) -> String {
    let g = &cfg.gentleman;
    let mut s = String::new();
    for (name, path) in [
        ("Gentle AI", &g.bin_gentle),
        ("Engram", &g.bin_engram),
        ("GGA", &g.bin_gga),
    ] {
        let state = executable(path)
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| "no instalado".into());
        s.push_str(&format!("{name}  ·  {state}\n"));
    }
    s.push_str(if g.automatico {
        "Seguimiento automático · activo\n"
    } else {
        "Seguimiento automático · apagado\n"
    });
    s.push_str(if g.engram && executable(&g.bin_engram).is_none() {
        "Memoria local · Engram pendiente de instalación"
    } else if g.engram {
        "Memoria local + Engram"
    } else {
        "Memoria local · Engram desactivado"
    });
    for (name, server) in &cfg.mcp {
        s.push_str(&format!(
            "\nMCP · {name}  {}",
            server.herramientas.join(", ")
        ));
    }
    s
}

pub enum Memory<'a> {
    Save(&'a str),
    Activity(&'a str),
    Document { topic: &'a str, text: &'a str },
    Search(&'a str),
    Context,
}
pub async fn engram(cfg: &Config, p: &Project, action: Memory<'_>) -> Result<String> {
    ensure!(
        cfg.gentleman.engram,
        "Activa gentleman.engram en neo.toml para conectar la memoria externa"
    );
    let mut cmd = process::command(&cfg.gentleman.bin_engram, &p.root)?;
    // Local memory operations should not check GitHub for a new release.
    // Offline update warnings also obscure a fresh project's empty result.
    cmd.env("ENGRAM_NO_UPDATE_CHECK", "1");
    if let Some(dir) = cfg
        .gentleman
        .datos_engram
        .as_deref()
        .map(expand)
        .or_else(|| {
            std::env::var_os("ENGRAM_DATA_DIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        })
    {
        ensure!(
            dir.is_absolute(),
            "Indica una ruta absoluta en gentleman.datos_engram o ENGRAM_DATA_DIR."
        );
        cmd.env("ENGRAM_DATA_DIR", dir);
    }
    let lookup = matches!(action, Memory::Context | Memory::Search(_));
    let args = match action {
        Memory::Activity(text) => vec![
            "save".into(),
            "Neo · Actividad reciente".into(),
            text.into(),
            "--topic".into(),
            "neo/actividad".into(),
            "--type".into(),
            "session_summary".into(),
        ],
        Memory::Document { topic, text } => vec![
            "save".into(),
            format!("Neo · {topic}"),
            text.into(),
            "--topic".into(),
            topic.into(),
            "--type".into(),
            "architecture".into(),
        ],
        Memory::Save(text) => {
            ensure!(
                !text.trim().starts_with('-')
                    && !text.trim().is_empty()
                    && text.len() <= 3000
                    && clean(text) == text,
                "Usa una nota de hasta 3000 bytes sin guion inicial"
            );
            let title = format!(
                "Neo · {}",
                cut(text.lines().next().unwrap_or("Decisión"), 80)
            );
            vec!["save".to_string(), title, text.into()]
        }
        Memory::Search(term) => {
            ensure!(
                !term.trim().starts_with('-')
                    && !term.trim().is_empty()
                    && term.len() <= 512
                    && !term.contains(char::is_control),
                "Escribe un término de hasta 512 bytes sin guion inicial"
            );
            vec!["search".into(), term.into()]
        }
        Memory::Context => vec!["context".into()],
    };
    cmd.args(args).arg("--project").arg(&p.key);
    let r = process::capture(cmd, 15, 16000).await?;
    // Engram creates the project on its first save. Match only that specific
    // empty lookup. A failed save, a different key or a store error must surface.
    if lookup
        && r.status.code() == Some(1)
        && r.stdout.trim().is_empty()
        && r.stderr.trim() == format!("engram: unknown project: {}", p.key)
    {
        return Ok("Todavía no hay recuerdos de este proyecto en Engram.".into());
    }
    ensure!(r.status.success(), "Engram · {}", r.summary());
    Ok(process::plain(r.stdout.trim()))
}
pub async fn gga(cfg: &Config, p: &Project) -> Result<process::Capture> {
    cfg.modelo
        .modo_local
        .route(crate::config::Motor::Servidor)?;
    ensure!(
        !cfg.modelo.nombre.is_empty()
            && cfg
                .modelo
                .nombre
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._/:+-".contains(c)),
        "Usa un nombre de modelo sencillo para GGA."
    );
    let mut cmd = process::command(&cfg.gentleman.bin_gga, &p.root)?;
    cmd.arg("run")
        .arg("--no-cache")
        .env("GGA_TIMEOUT", cfg.modelo.espera_seg.to_string())
        .env("GGA_PROVIDER", format!("lmstudio:{}", cfg.modelo.nombre))
        .env("LMSTUDIO_HOST", cfg.modelo.url.trim_end_matches('/'));
    process::capture(cmd, cfg.modelo.espera_seg + 5, 20000).await
}
/// The upstream CLI also exits successfully if no file matched or strict mode is off.
pub fn gga_approved(out: &process::Capture) -> bool {
    out.status.success()
        && process::plain(&out.stdout)
            .lines()
            .rev()
            .find(|s| !s.trim().is_empty())
            .is_some_and(|line| {
                matches!(line.trim(), "✅ CODE REVIEW PASSED" | "CODE REVIEW PASSED")
            })
}
pub async fn doctor(cfg: &Config, p: &Project) -> Result<process::Capture> {
    let mut cmd = process::command(&cfg.gentleman.bin_gentle, &p.root)?;
    cmd.arg("doctor");
    process::capture(cmd, 45, 20000).await
}

const LIMIT: usize = 1024 * 1024;
struct Rpc {
    _group: Group,
    send: ChildStdin,
    recv: BufReader<ChildStdout>,
}
impl Rpc {
    async fn connect(s: &Mcp, dir: &Path) -> Result<Self> {
        let mut cmd = process::command(&s.programa, dir)?;
        cmd.args(&s.argumentos)
            .stdin(Stdio::piped())
            .stderr(Stdio::null());
        for key in &s.variables {
            cmd.env(
                key,
                std::env::var_os(key).with_context(|| format!("Falta la variable {key}"))?,
            );
        }
        let mut group = Group(cmd.spawn()?);
        let mut rpc = Self {
            send: group.0.stdin.take().unwrap(),
            recv: BufReader::new(group.0.stdout.take().unwrap()),
            _group: group,
        };
        let info=rpc.request(1,"initialize",json!({"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"neo","version":env!("CARGO_PKG_VERSION")}})).await?;
        ensure!(
            matches!(
                info["protocolVersion"].as_str(),
                Some("2025-11-25" | "2025-06-18" | "2025-03-26" | "2024-11-05")
            ),
            "El servidor MCP requiere otra versión del protocolo"
        );
        ensure!(
            info["capabilities"].get("tools").is_some(),
            "El servidor MCP no declara herramientas"
        );
        rpc.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await?;
        Ok(rpc)
    }
    async fn send(&mut self, msg: Value) -> Result<()> {
        let data = serde_json::to_vec(&msg)?;
        ensure!(data.len() <= LIMIT, "Solicitud MCP demasiado grande");
        self.send.write_all(&data).await?;
        self.send.write_all(b"\n").await?;
        self.send.flush().await?;
        Ok(())
    }
    async fn request(&mut self, id: u64, method: &str, params: Value) -> Result<Value> {
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}))
            .await?;
        for _ in 0..128 {
            let mut line = vec![];
            let n = (&mut self.recv)
                .take((LIMIT + 1) as u64)
                .read_until(b'\n', &mut line)
                .await?;
            ensure!(
                n > 0 && n <= LIMIT,
                "Se cerró el servidor MCP o excedió el límite de respuesta"
            );
            let v: Value = serde_json::from_slice(&line).context("Respuesta MCP inválida")?;
            ensure!(v["jsonrpc"] == "2.0", "Versión JSON-RPC inválida");
            if let Some(method) = v["method"].as_str() {
                if let Some(q) = v.get("id") {
                    let mut reply = json!({"jsonrpc":"2.0","id":q});
                    if method == "ping" {
                        reply["result"] = json!({});
                    } else {
                        reply["error"] = json!({"code":-32601,"message":"Método no disponible"});
                    }
                    self.send(reply).await?;
                }
                continue;
            }
            ensure!(v["id"] == id, "Identificador MCP inesperado");
            if let Some(e) = v.get("error") {
                bail!(
                    "MCP · {}",
                    cut(e["message"].as_str().unwrap_or("falló la petición"), 500)
                )
            }
            return v.get("result").cloned().context("Falta el resultado MCP");
        }
        bail!("Demasiados eventos MCP sin respuesta")
    }
}
pub fn allowed_server<'a>(cfg: &'a Config, name: &str, tool: Option<&str>) -> Result<&'a Mcp> {
    let server = cfg
        .mcp
        .get(name)
        .context("El servidor MCP no figura en tu configuración de usuario")?;
    if let Some(t) = tool {
        ensure!(
            server.herramientas.iter().any(|name| name == t),
            "Herramienta MCP no habilitada"
        );
    }
    Ok(server)
}
pub async fn mcp(
    cfg: &Config,
    p: &Project,
    name: &str,
    call: Option<(&str, &Value)>,
) -> Result<String> {
    let server = allowed_server(cfg, name, call.map(|(t, _)| t))?;
    tokio::time::timeout(Duration::from_secs(45), async {
        let mut rpc = Rpc::connect(server, &p.root).await?;
        let mut cursor = None;
        let mut list = Vec::new();
        for i in 0..12 {
            let params = cursor
                .take()
                .map(|c: Value| json!({"cursor":c}))
                .unwrap_or(json!({}));
            let r = rpc.request(2 + i, "tools/list", params).await?;
            let tools = r["tools"]
                .as_array()
                .context("El servidor no devolvió el catálogo MCP")?;
            for item in tools {
                if item["name"]
                    .as_str()
                    .is_some_and(|t| server.herramientas.iter().any(|n| n == t))
                {
                    list.push(item.clone());
                }
            }
            cursor = r.get("nextCursor").filter(|c| c.is_string()).cloned();
            if cursor.is_none() {
                break;
            }
        }
        if let Some((tool, args)) = call {
            ensure!(
                args.is_object() && list.iter().any(|t| t["name"] == tool),
                "Acción no anunciada o parámetros inválidos"
            );
            let result = rpc
                .request(20, "tools/call", json!({"name":tool,"arguments":args}))
                .await?;
            let text = result["content"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|b| b["text"].as_str())
                .collect::<Vec<_>>()
                .join("\n");
            let text = if text.is_empty() {
                result["structuredContent"].to_string()
            } else {
                text
            };
            ensure!(result["isError"] != true, "MCP · {}", cut(&text, 500));
            Ok(clean(cut(&text, 18000)))
        } else {
            Ok(clean(cut(&serde_json::to_string_pretty(&list)?, 20000)))
        }
    })
    .await
    .context("El servidor MCP tardó más de 45 s")?
}
