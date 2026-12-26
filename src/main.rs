use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use neocat_rs::{
    agent::{Job, Mode},
    cli,
    config::{Motor, Paths},
    gentle,
    store::{Project, clean},
};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "neo",
    version,
    about = "Neo · tu gato programador en la terminal"
)]
struct Cli {
    /// Carpeta de trabajo de esta sesión.
    #[arg(short = 'C', long, default_value = ".", global = true)]
    dir: PathBuf,
    /// Elige un motor para esta sesión. Auto usa únicamente modelos locales.
    #[arg(long, value_enum, global = true)]
    modelo: Option<Motor>,
    /// Deja quieto al gato.
    #[arg(long, global = true)]
    sin_animacion: bool,
    #[command(subcommand)]
    comando: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
    /// Habla con Neo desde una línea. En una tubería solo se permiten lecturas.
    #[command(alias = "ask")]
    Preguntar {
        texto: String,
        #[arg(long)]
        solo_lectura: bool,
        #[arg(long)]
        skill: Option<String>,
    },
    /// Revisa una pregunta sin historial ni herramientas de escritura.
    Revisar { texto: String },
    /// Muestra los cambios rastreados por Git.
    Cambios,
    /// Propone revertir el último cambio de Neo.
    Deshacer,
    /// Enumera las skills disponibles para el siguiente turno.
    Skills,
    /// Muestra las integraciones de Gentleman y MCP.
    Gentleman {
        #[arg(long)]
        doctor: bool,
    },
    /// Revisa lo preparado en Git con Guardian Angel.
    Gga,
    /// Consulta la memoria externa de este proyecto.
    Engram {
        #[arg(long, conflicts_with = "buscar")]
        guardar: Option<String>,
        #[arg(long)]
        buscar: Option<String>,
    },
    /// Lista o invoca herramientas permitidas en un servidor MCP.
    Mcp {
        servidor: String,
        accion: Option<String>,
        #[arg(default_value = "{}")]
        argumentos: String,
    },
    /// Muestra dónde se guardará neo.toml. Solo escribe con --aplicar.
    Instalar {
        #[arg(long)]
        aplicar: bool,
    },
    /// Muestra la actividad sin revelar la conversación.
    #[command(alias = "status")]
    Estado {
        #[arg(long)]
        json: bool,
    },
    /// Interrumpe el trabajo en esta carpeta.
    Parar,
    /// Guarda una decisión en la memoria local del proyecto.
    Recordar { texto: String },
    /// Consulta las decisiones anteriores.
    Memoria {
        #[arg(default_value = "")]
        buscar: String,
    },
    /// Inicia o muestra un objetivo recuperable.
    Plan {
        #[arg(default_value = "")]
        objetivo: String,
    },
    /// Lista las sesiones de este proyecto.
    Sesiones,
}
async fn run() -> Result<()> {
    let args = Cli::parse();
    let paths = Paths::discover()?;
    if let Some(Action::Instalar { aplicar }) = args.comando {
        println!("{}", paths.install(aplicar)?);
        return Ok(());
    }
    let p = Project::at(&paths, &args.dir)?;
    let mut cfg = paths.load()?;
    if let Some(m) = args.modelo {
        cfg.modelo.motor = m;
    }
    cfg.ui.reduced_motion |= args.sin_animacion;
    let result = match args.comando {
        Some(Action::Preguntar {
            texto,
            solo_lectura,
            skill,
        }) => {
            use std::io::IsTerminal;
            let mode = if solo_lectura
                || !std::io::stdin().is_terminal()
                || !std::io::stderr().is_terminal()
            {
                Mode::Read
            } else {
                Mode::Work
            };
            cli::run(
                Job::Chat {
                    prompt: texto,
                    mode,
                    skill,
                },
                &cfg,
                &p,
            )
            .await?
        }
        Some(Action::Revisar { texto }) => {
            cli::run(
                Job::Chat {
                    prompt: texto,
                    mode: Mode::Review,
                    skill: None,
                },
                &cfg,
                &p,
            )
            .await?
        }
        Some(Action::Cambios) => cli::run(Job::Diff, &cfg, &p).await?,
        Some(Action::Deshacer) => cli::run(Job::Undo, &cfg, &p).await?,
        Some(Action::Skills) => gentle::catalog(&cfg, &p),
        Some(Action::Gentleman { doctor }) => {
            if doctor {
                cli::run(Job::GentleDoctor, &cfg, &p).await?
            } else {
                gentle::inventory(&cfg)
            }
        }
        Some(Action::Gga) => cli::run(Job::Gga, &cfg, &p).await?,
        Some(Action::Engram { guardar, buscar }) => {
            cli::run(
                if let Some(note) = guardar {
                    Job::EngramSave(note)
                } else {
                    Job::EngramRead(buscar.unwrap_or_default())
                },
                &cfg,
                &p,
            )
            .await?
        }
        Some(Action::Mcp {
            servidor,
            accion,
            argumentos,
        }) => {
            let tool = if let Some(name) = accion {
                Some((name, serde_json::from_str(&argumentos)?))
            } else {
                None
            };
            cli::run(
                Job::Mcp {
                    server: servidor,
                    tool,
                },
                &cfg,
                &p,
            )
            .await?
        }
        Some(Action::Estado { json }) => {
            let s = p.status()?;
            if json {
                serde_json::to_string_pretty(&s)?
            } else {
                format!("{} · {}  {}", s.proyecto, s.estado, s.detalle)
            }
        }
        Some(Action::Parar) => if p.stop()? {
            "Le pedí a Neo que se detenga."
        } else {
            "Neo está en reposo."
        }
        .into(),
        Some(Action::Recordar { texto }) => {
            let _lock = p.lock()?;
            let mut j = p.journal()?;
            j.remember(&texto)?;
            p.persist(&j)?;
            "Lo recordaré en esta carpeta.".into()
        }
        Some(Action::Memoria { buscar }) => p.journal()?.recall(&buscar),
        Some(Action::Plan { objetivo }) => {
            if objetivo.trim().is_empty() {
                p.journal()?.plan("")?
            } else {
                let _lock = p.lock()?;
                let mut j = p.journal()?;
                let result = j.plan(&objetivo)?;
                p.persist(&j)?;
                result
            }
        }
        Some(Action::Sesiones) => p.journal()?.list(),
        _ => bail!("Usa neo --help para ver los comandos."),
    };
    println!("{}", clean(&result));
    Ok(())
}
#[tokio::main(worker_threads = 3)]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("Neo · {}", clean(&format!("{e:#}")));
        std::process::exit(1)
    }
}
