use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use neocat_rs::{
    agent::{Job, Mode},
    cli,
    config::{LocalMode, Motor, Paths},
    config::{executable, expand},
    gentle, model,
    store::{Project, clean},
    voice,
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
    /// Ensaya los permisos con el gato sin modelos, micrófono ni escrituras en el proyecto.
    Demo,
    /// Abre o retoma una sesión de tmux por carpeta.
    Tmux,
    /// Abre la interfaz de conversación.
    #[command(alias = "attach")]
    Abrir,
    /// Comprueba herramientas, pesos y conectividad local sin grabar por defecto.
    Doctor {
        #[arg(long, conflicts_with = "sin_mic")]
        mic: bool,
        #[arg(long)]
        sin_mic: bool,
        /// Solo lee los últimos errores de detención de Windows, también desde WSL.
        #[arg(long, conflicts_with = "mic")]
        windows: bool,
    },
    /// Dictado y transcripción locales.
    Voz {
        #[command(subcommand)]
        accion: Voz,
    },
    /// Habla con Neo desde una línea. En una tubería solo se permiten lecturas.
    #[command(alias = "ask")]
    Preguntar {
        texto: String,
        #[arg(long)]
        solo_lectura: bool,
        #[arg(long)]
        skill: Option<String>,
    },
    /// Revisa los cambios locales de Git o una pregunta concreta, sin historial.
    Revisar {
        texto: Option<String>,
        /// Propone ejecutar cargo test --locked antes de analizar el parche.
        #[arg(long, conflicts_with = "texto")]
        probar: bool,
    },
    /// Muestra los cambios rastreados por Git.
    Cambios,
    /// Consulta una dirección HTTPS o busca palabras en la web.
    Web {
        #[arg(required = true, num_args = 1..)]
        consulta: Vec<String>,
    },
    /// Ver actividad o elegir el seguimiento, Engram y la web de esta carpeta.
    Automatico {
        #[arg(value_enum)]
        modo: Option<neocat_rs::config::Automation>,
    },
    /// Muestra el contexto, la respuesta máxima y las acciones por turno.
    Contexto,
    /// Enumera lo que puede hacer el modelo en la carpeta actual.
    Capacidades,
    /// Muestra el acceso del sistema y elige un perfil para esta carpeta.
    Permisos {
        #[arg(value_enum)]
        perfil: Option<neocat_rs::access::Profile>,
    },
    /// Propone un comando con sus argumentos. Usa neo ejecutar -- git status.
    Ejecutar {
        #[arg(required = true, trailing_var_arg = true)]
        argv: Vec<String>,
    },
    /// Ajusta las lecturas de sitios permitidos para esta carpeta.
    Internet {
        #[arg(value_parser=["pregunta","automatico","directo","apagado","cambiar","permitir","bloquear"])]
        modo: Option<String>,
        /// Un dominio exacto para permitir o bloquear, por ejemplo docs.rs.
        dominio: Option<String>,
    },
    /// Elige el razonamiento local para esta carpeta.
    #[command(alias = "think")]
    Pensar {
        #[arg(value_parser=["bajo","maximo","cambiar"])]
        modo: Option<String>,
    },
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
    /// Prepara la configuración o herramientas opcionales. Solo escribe con --aplicar.
    Instalar {
        #[arg(long)]
        aplicar: bool,
        /// Crea la configuración automática e instala las herramientas de Gentleman.
        #[arg(long, conflicts_with = "gentleman")]
        automatico: bool,
        /// Instala herramientas solo para Neo, con versiones verificadas.
        #[arg(long,value_enum,num_args=0..=1,default_missing_value="todos")]
        gentleman: Option<neocat_rs::install::Package>,
        /// Directorio de paquetes locales para instalar sin usar la red.
        #[arg(long)]
        desde: Option<PathBuf>,
    },
    /// Muestra la actividad sin revelar la conversación.
    #[command(alias = "status")]
    Estado {
        #[arg(long)]
        json: bool,
    },
    /// Sigue los cambios de actividad hasta Ctrl+C.
    #[command(alias = "events")]
    Eventos {
        #[arg(long)]
        json: bool,
    },
    /// Interrumpe el trabajo en esta carpeta.
    Parar {
        /// Interrumpe los turnos activos en todos tus proyectos de Neo.
        #[arg(long)]
        todas: bool,
    },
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
    /// Gestiona tareas y comprobaciones. Consulta neo odd ayuda.
    Odd {
        #[arg(trailing_var_arg = true)]
        argumentos: Vec<String>,
    },
    /// Lista las sesiones de este proyecto.
    Sesiones,
}
#[derive(Subcommand)]
enum Voz {
    /// Modelos, entrada y modo.
    Estado,
    /// Lee un WAV PCM de 16 kHz. No lo envía al agente.
    Transcribir { archivo: PathBuf },
    /// Graba una muestra de un segundo para medir el nivel.
    Probar,
    /// Guarda la preferencia en esta carpeta.
    Modo {
        #[arg(value_parser=["esperar","mandar","cambiar"])]
        modo: Option<String>,
    },
    /// Vocabulario de esta carpeta para Whisper.
    Pistas,
}
async fn run() -> Result<()> {
    let args = Cli::parse();
    if matches!(args.comando, Some(Action::Doctor { windows: true, .. })) {
        println!("{}", clean(&cli::windows_events().await?));
        return Ok(());
    }
    let paths = Paths::discover()?;
    if let Some(Action::Instalar {
        aplicar,
        automatico,
        gentleman,
        desde,
    }) = args.comando
    {
        let desde = if automatico || gentleman.is_some() {
            desde.or_else(neocat_rs::install::bundled)
        } else {
            desde
        };
        let report = if automatico {
            neocat_rs::install::automatic(&paths, aplicar, desde.as_deref()).await?
        } else if let Some(group) = gentleman {
            neocat_rs::install::install(&paths, group, aplicar, desde.as_deref()).await?
        } else {
            if desde.is_some() {
                bail!("Usa --desde con --gentleman o --automatico.");
            }
            paths.install(aplicar)?
        };
        println!("{}", clean(&report));
        return Ok(());
    }
    let p = Project::at(&paths, &args.dir)?;
    let mut cfg = paths.load()?;
    if let Some(m) = args.modelo {
        cfg.modelo.motor = m;
    }
    cfg.ui.reduced_motion |= args.sin_animacion;
    if matches!(
        args.comando,
        Some(
            Action::Voz { .. }
                | Action::Doctor { .. }
                | Action::Internet { .. }
                | Action::Permisos { .. }
                | Action::Gentleman { .. }
                | Action::Automatico { .. }
                | Action::Contexto
                | Action::Capacidades
                | Action::Pensar { .. }
        )
    ) {
        p.journal()?.preferences(&mut cfg);
    }
    let result = match args.comando {
        None | Some(Action::Abrir) => {
            p.journal()?.preferences(&mut cfg);
            neocat_rs::install::resume(&paths, &mut cfg).await?;
            return neocat_rs::ui::run(cfg, p, false).await;
        }
        Some(Action::Demo) => return neocat_rs::ui::run(cfg, p, true).await,
        Some(Action::Contexto) => model::context_report(&cfg, &p.journal()?),
        Some(Action::Capacidades) => {
            neocat_rs::agent::capabilities(&cfg, &p, &p.journal()?, Mode::Work)
        }
        Some(Action::Tmux) => return neocat_rs::ui::tmux(&p, &cfg),
        Some(Action::Voz { accion }) => match accion {
            Voz::Estado => voice::info(&cfg.voz),
            Voz::Transcribir { archivo } => voice::wav(&cfg.voz, &p, &archivo).await?,
            Voz::Probar => voice::check_mic(&cfg.voz, &p).await?,
            Voz::Pistas => voice::hints(&p).await,
            Voz::Modo { modo } => {
                if let Some(modo) = modo {
                    let _lease = p.lock()?;
                    let mut j = p.journal()?;
                    j.preferences(&mut cfg);
                    cfg.voz.enviar = if modo == "cambiar" {
                        !cfg.voz.enviar
                    } else {
                        modo == "mandar"
                    };
                    j.auto_voice = Some(cfg.voz.enviar);
                    p.persist(&j)?;
                }
                format!(
                    "Dictado · {}",
                    if cfg.voz.enviar { "mandar" } else { "esperar" }
                )
            }
        },
        Some(Action::Doctor { mic, .. }) => {
            let ready = |v: bool| if v { "disponible" } else { "no disponible" };
            let local =
                cfg.modelo.modo_local == LocalMode::Normal && model::health(&cfg).await.is_ok();
            let server = match cfg.modelo.modo_local {
                LocalMode::Normal => ready(local),
                LocalMode::Pausa => "en pausa",
                LocalMode::Cpu => "desactivado en modo CPU",
                LocalMode::Hibrido => "desactivado en modo híbrido",
            };
            let gguf =
                executable(&cfg.modelo.binario).is_some() && expand(&cfg.modelo.pesos).is_file();
            let mut report = format!(
                "Neo · {} · {}\nConfiguración · {}\nServidor local · {}\nGGUF y llama-completion · {}\nToken de pasarela NVIDIA · {}\n\n{}\n\n{}",
                p.name,
                cfg.modelo.motor.label(),
                paths.config.display(),
                server,
                if cfg.modelo.modo_local == LocalMode::Pausa {
                    "en pausa"
                } else {
                    ready(gguf)
                },
                model::credential(&cfg).label(),
                voice::info(&cfg.voz),
                gentle::inventory(&cfg)
            );
            if cfg.modelo.hybrid() {
                let device = model::cuda_device(&cfg.modelo).await;
                let status = device.map_or_else(
                    || "CUDA no disponible · se usará CPU".to_owned(),
                    |id| format!("{id} disponible · GPU + RAM"),
                );
                report.push_str(&format!("\n\n{} · {status}", cfg.modelo.display_name()));
            }
            if mic {
                report.push_str(&format!(
                    "\n{}",
                    voice::check_mic(&cfg.voz, &p)
                        .await
                        .unwrap_or_else(|e| e.to_string())
                ));
            }
            report.push_str(&format!(
                "\nWeb · {} · curl {}",
                cfg.web.modo.label(),
                ready(executable(&cfg.web.bin_curl).is_some())
            ));
            report.push_str(&format!("\n\n{}", neocat_rs::access::report(&cfg, &p)));
            report.push_str(&format!(
                "\n\n{}",
                model::context_report(&cfg, &p.journal()?)
            ));
            if (cfg.modelo.cpu_only() || cfg.modelo.hybrid()) && !gguf {
                report.push_str(
                    "\nConfigura los pesos y llama-completion en neo.toml para usar la CPU.",
                );
            } else if cfg.modelo.modo_local == LocalMode::Normal && !local && !gguf {
                report.push_str(
                    "\nConfigura los pesos y llama-completion en neo.toml o inicia llama-server.",
                );
            }
            report
        }
        Some(Action::Preguntar {
            texto,
            solo_lectura,
            skill,
        }) => {
            use std::io::IsTerminal;
            let mode = if solo_lectura
                || !std::io::stdin().is_terminal()
                || !std::io::stdout().is_terminal()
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
        Some(Action::Revisar {
            texto: None,
            probar,
        }) => cli::run(Job::ReviewGit { test: probar }, &cfg, &p).await?,
        Some(Action::Revisar {
            texto: Some(texto), ..
        }) => {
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
        Some(Action::Web { consulta }) => cli::run(Job::Web(consulta.join(" ")), &cfg, &p).await?,
        Some(Action::Automatico { modo }) => {
            let _lease = modo.map(|_| p.lock()).transpose()?;
            let mut j = p.journal()?;
            if let Some(mode) = modo {
                neocat_rs::access::Setting::Automation(mode).set(&mut j);
                p.persist(&j)?;
            }
            j.preferences(&mut cfg);
            neocat_rs::access::startup_report(&cfg, &j)
        }
        Some(Action::Permisos { perfil }) => {
            if let Some(profile) = perfil {
                let _lease = p.lock()?;
                let mut j = p.journal()?;
                j.permisos = Some(profile);
                j.preferences(&mut cfg);
                p.persist(&j)?;
            }
            neocat_rs::access::report(&cfg, &p)
        }
        Some(Action::Ejecutar { argv }) => cli::run(Job::Command(argv), &cfg, &p).await?,
        Some(Action::Internet { modo, dominio }) => {
            if let Some(modo) = modo {
                let _lease = p.lock()?;
                let mut j = p.journal()?;
                j.preferences(&mut cfg);
                let input = match dominio {
                    Some(host) => format!("{modo} {host}"),
                    None => modo,
                };
                neocat_rs::access::Setting::internet(cfg.web.modo, &input)?.set(&mut j);
                p.persist(&j)?;
                j.preferences(&mut cfg);
            }
            cfg.web.report()
        }
        Some(Action::Pensar { modo }) => {
            if let Some(modo) = modo {
                let _lease = p.lock()?;
                let mut j = p.journal()?;
                j.preferences(&mut cfg);
                j.set_thinking(&mut cfg, &modo)?;
                p.persist(&j)?;
            }
            format!(
                "Razonamiento local · {}",
                if cfg.modelo.pensar { "máximo" } else { "bajo" }
            )
        }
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
        Some(Action::Eventos { json }) => return cli::events(&p, json).await,
        Some(Action::Parar { todas: true }) => format!(
            "Proyectos a los que pedí parar · {}",
            Project::stop_all(&paths)?
        ),
        Some(Action::Parar { todas: false }) => if p.stop()? {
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
        Some(Action::Odd { argumentos }) => cli::odd(&p, &cfg, &argumentos.join(" ")).await?,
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
