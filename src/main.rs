use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use neocat_rs::{
    config::Paths,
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
    #[command(subcommand)]
    comando: Option<Action>,
}

#[derive(Subcommand)]
enum Action {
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
fn run() -> Result<()> {
    let args = Cli::parse();
    let paths = Paths::discover()?;
    if let Some(Action::Instalar { aplicar }) = args.comando {
        println!("{}", paths.install(aplicar)?);
        return Ok(());
    }
    let p = Project::at(&paths, &args.dir)?;
    let result = match args.comando {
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
fn main() {
    if let Err(e) = run() {
        eprintln!("Neo · {}", clean(&format!("{e:#}")));
        std::process::exit(1)
    }
}
