#![cfg(target_os = "linux")]
use neocat_rs::{
    agent::{Event, Job, Mode, Running},
    config::{Config, LocalMode, Mcp, Motor, Paths},
    gentle::{self, Memory},
    store::{Journal, Project, unique},
};
use serde_json::json;
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

struct Lab {
    dir: PathBuf,
    p: Project,
    cfg: Config,
}
impl Lab {
    fn make() -> Self {
        let dir = std::env::temp_dir().join(format!("neo-{}", unique()));
        fs::create_dir_all(dir.join("src")).unwrap();
        let p = Project::at(
            &Paths {
                config: dir.join("neo.toml"),
                state: dir.join("datos"),
            },
            &dir.join("src"),
        )
        .unwrap();
        let mut cfg = Config::default();
        cfg.modelo.motor = Motor::Gguf;
        cfg.modelo.pesos = dir.join("modelo");
        fs::write(&cfg.modelo.pesos, "").unwrap();
        cfg.gentleman.skills.clear();
        Self { dir, p, cfg }
    }
    fn fixture(&self, name: &str, script: &str) -> PathBuf {
        let file = self.dir.join(name);
        fs::write(&file, format!("#!/bin/sh\nset -eu\n{script}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
        file
    }
    async fn run(&self, job: Job, consent: bool) -> (anyhow::Result<String>, usize, Journal) {
        let _lease = self.p.lock().unwrap();
        let mut j = self.p.journal().unwrap();
        let mut count = 0;
        let mut active = Running::start(job, &self.cfg, &self.p, &j);
        loop {
            let evt = active.events.recv().await.unwrap();
            active.record(&evt, &self.p, &mut j).unwrap();
            match evt {
                Event::Approval(a) => {
                    count += 1;
                    assert!(self.p.status().unwrap().activo);
                    let _ = a.reply.send(consent);
                }
                Event::Done(result) => return (result, count, j),
                _ => (),
            }
        }
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
fn chat(mode: Mode) -> Job {
    Job::Chat {
        mode,
        prompt: "Ajusta saludo".into(),
        skill: None,
    }
}
#[tokio::test]
async fn rechazar_aceptar_y_deshacer() {
    let mut l = Lab::make();
    let file = l.p.root.join("nota");
    fs::write(&file, "hola").unwrap();
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
 for arg;do file=$arg;done
 if grep -q 'Guardado · nota' "$file"; then echo 'Cambio completo'
 else echo '{"herramienta":"editar","argumentos":{"ruta":"nota","original":"hola","nuevo":"adiós"}}'
 fi"#,
    );
    let (a, n, _) = l.run(chat(Mode::Work), false).await;
    assert!(a.is_err());
    assert_eq!(n, 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), "hola");
    let (a, n, _) = l.run(chat(Mode::Read), true).await;
    assert!(a.is_err());
    assert_eq!(n, 0);
    let (a, n, j) = l.run(chat(Mode::Work), true).await;
    assert_eq!(a.unwrap(), "Cambio completo");
    assert_eq!(n, 1);
    assert_eq!(j.changes.len(), 1);
    assert_eq!(fs::read_to_string(&file).unwrap(), "adiós");
    let (a, n, j) = l.run(Job::Undo, true).await;
    a.unwrap();
    assert_eq!(n, 1);
    assert!(j.changes.is_empty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "hola");
    assert!(
        !fs::read_dir(&l.p.state)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".consulta"))
    );
}
#[tokio::test]
async fn comandos_necesitan_aprobacion_y_dejan_evidencia() {
    let l = Lab::make();
    let mut j = Journal::default();
    j.plan("comprobar").unwrap();
    l.p.persist(&j).unwrap();
    let job = || Job::Command(vec!["touch".into(), "hecho".into()]);
    let (_, count, _) = l.run(job(), false).await;
    assert_eq!(count, 1);
    assert!(!l.p.root.join("hecho").exists());
    let (result, _, j) = l.run(job(), true).await;
    result.unwrap();
    assert!(l.p.root.join("hecho").is_file());
    assert_eq!(j.feature.unwrap().evidence.len(), 1);
}
#[tokio::test]
async fn engram_recibe_solo_su_proyecto_y_no_interpreta_opciones() {
    let mut l = Lab::make();
    l.cfg.gentleman.bin_engram = l.fixture("engram", r#"printf "%s\n" "$@""#);
    assert!(gentle::engram(&l.cfg, &l.p, Memory::Context).await.is_err());
    l.cfg.gentleman.engram = true;
    let out = gentle::engram(&l.cfg, &l.p, Memory::Save("Prefiero Rust"))
        .await
        .unwrap();
    assert!(out.starts_with("save\nNeo · Prefiero Rust\nPrefiero Rust\n--project\n"));
    assert!(out.ends_with(&l.p.key));
    assert!(
        gentle::engram(&l.cfg, &l.p, Memory::Search("--all"))
            .await
            .is_err()
    );
}
#[tokio::test]
async fn mcp_negocia_filtra_y_pide_permiso() {
    let mut l = Lab::make();
    let prog=l.fixture("docs",r#"
 read -r inicio
 echo "$inicio" | grep -q initialize
 echo '{"jsonrpc":"2.0","id":1,"result":{"protocolVersion":"2025-06-18","capabilities":{"tools":{}}}}'
 read -r ok
 read -r list
 echo "$list" | grep -q 'tools/list'
 echo '{"jsonrpc":"2.0","id":2,"result":{"tools":[{"name":"libro"},{"name":"otro"}]}}'
 read -r call
 echo "$call" | grep -q 'libro'
 echo '{"jsonrpc":"2.0","id":20,"result":{"content":[{"type":"text","text":"documentación"}]}}'
 "#);
    l.cfg.mcp.insert(
        "docs".into(),
        Mcp {
            programa: prog,
            argumentos: vec![],
            variables: vec![],
            herramientas: vec!["libro".into()],
        },
    );
    let job = |tool: &str| Job::Mcp {
        server: "docs".into(),
        tool: Some((tool.into(), json!({"tema":"rust"}))),
    };
    let (r, n, _) = l.run(job("otro"), true).await;
    assert!(r.is_err());
    assert_eq!(n, 0);
    let (r, n, _) = l.run(job("libro"), false).await;
    assert!(r.is_err());
    assert_eq!(n, 1);
    let (r, n, _) = l.run(job("libro"), true).await;
    assert_eq!(r.unwrap(), "documentación");
    assert_eq!(n, 1);
}
#[test]
fn solo_una_sesion_por_carpeta() {
    let l = Lab::make();
    let a = l.p.lock().unwrap();
    assert!(l.p.lock().is_err());
    assert!(l.p.stop().unwrap());
    assert!(l.p.take_stop());
    assert!(!l.p.take_stop());
    drop(a);
    assert!(!l.p.status().unwrap().activo);
}
#[tokio::test]
async fn pruebas_fallidas_no_cierran_el_plan() {
    let l = Lab::make();
    let mut j = Journal::default();
    j.plan("revisar").unwrap();
    l.p.persist(&j).unwrap();
    let (r, n, mut j) = l.run(Job::Command(vec!["false".into()]), true).await;
    assert_eq!(n, 1);
    assert!(r.unwrap_err().to_string().contains("Salida · 1"));
    assert!(j.close().is_err());
}

#[tokio::test]
async fn gentle_ai_solo_ejecuta_el_diagnostico_autorizado() {
    let mut l = Lab::make();
    l.cfg.gentleman.bin_gentle = l.fixture(
        "gentle-ai",
        r#"[ "$#" = 1 ] && [ "$1" = doctor ] || exit 3
touch visitado
printf 'diagnóstico listo'"#,
    );
    let (r, n, _) = l.run(Job::GentleDoctor, false).await;
    assert!(r.unwrap_err().is::<neocat_rs::agent::Declined>());
    assert_eq!(n, 1);
    assert!(!l.p.root.join("visitado").exists());
    let (r, n, _) = l.run(Job::GentleDoctor, true).await;
    assert_eq!(n, 1);
    assert!(r.unwrap().contains("diagnóstico listo"));
}

#[tokio::test]
async fn guardian_angel_solo_valida_el_mismo_indice() {
    let mut l = Lab::make();
    let git = |args: &[&str]| {
        assert!(
            std::process::Command::new("git")
                .current_dir(&l.p.root)
                .env_clear()
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    };
    git(&["init", "-q"]);
    let mut j = Journal::default();
    j.plan("Validar el índice").unwrap();
    l.p.persist(&j).unwrap();
    l.cfg.gentleman.bin_gga = l.fixture(
        "gga",
        r#"
        [ "$#" = 2 ]
        [ "$1" = run ]
        [ "$2" = --no-cache ]
        [ "$GGA_PROVIDER" = lmstudio:qwen3.6 ]
        [ "$LMSTUDIO_HOST" = http://127.0.0.1:8080/v1 ]
        echo 'revisión lista'
        printf '\033[32m✅ CODE REVIEW PASSED\033[0m\n\n\033[0m\n'
    "#,
    );
    let (r, _, _) = l.run(Job::Gga, true).await;
    assert!(
        r.unwrap_err()
            .to_string()
            .contains("No hay cambios preparados")
    );
    fs::write(l.p.root.join("prueba.rs"), "fn main() {}").unwrap();
    git(&["add", "prueba.rs"]);
    let (r, n, j) = l.run(Job::Gga, true).await;
    assert!(r.unwrap().contains("revisión lista"));
    assert_eq!(n, 1);
    assert!(j.feature.unwrap().evidence[0].contains("prueba.rs"));
    l.cfg.gentleman.bin_gga = l.fixture("gga", "echo 'No matching files staged for commit'");
    let (r, _, j) = l.run(Job::Gga, true).await;
    assert!(r.unwrap_err().to_string().contains("no confirmó"));
    assert_eq!(j.feature.unwrap().evidence.len(), 1);
    l.cfg.gentleman.bin_gga = l.fixture(
        "gga",
        "echo otro > prueba.rs\ngit add prueba.rs\necho 'CODE REVIEW PASSED'",
    );
    let (r, _, j) = l.run(Job::Gga, true).await;
    assert!(r.unwrap_err().to_string().contains("índice cambió"));
    assert_eq!(j.feature.unwrap().evidence.len(), 1);
}

#[tokio::test]
async fn solo_carga_la_skill_elegida_y_evade_enlaces_externos() {
    let mut l = Lab::make();
    let root = l.p.root.join("skills");
    fs::create_dir_all(root.join("pruebas")).unwrap();
    fs::create_dir_all(root.join("enlace")).unwrap();
    fs::write(root.join("pruebas/SKILL.md"), "EJEMPLO_DE_SKILL").unwrap();
    fs::write(l.dir.join("privada"), "fuera").unwrap();
    std::os::unix::fs::symlink(l.dir.join("privada"), root.join("enlace/SKILL.md")).unwrap();
    let catalog = gentle::skills(&l.cfg, &l.p);
    assert_eq!(catalog.len(), 1);
    assert!(gentle::skill_text(&l.cfg, &l.p, "enlace").is_err());
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg;do file=$arg;done
        if grep -q 'EJEMPLO_DE_SKILL' "$file"; then echo leída; else echo ausente; fi
    "#,
    );
    assert_eq!(l.run(chat(Mode::Read), true).await.0.unwrap(), "ausente");
    let job = Job::Chat {
        prompt: "prueba".into(),
        skill: Some("pruebas".into()),
        mode: Mode::Read,
    };
    assert_eq!(l.run(job, true).await.0.unwrap(), "leída");
}
#[tokio::test]
async fn web_pregunta_antes_de_hacer_una_consulta_y_respeta_los_dominios() {
    use neocat_rs::config::Internet;
    let mut l = Lab::make();
    l.cfg.web.bin_curl = l.fixture(
        "curl",
        r#"
        [ "$1" = --disable ]
        for arg; do url=$arg; done
        [ "$url" = 'https://docs.rs/serde/' ]
        touch leido
        printf '<h1>Documentación</h1><script>oculto</script>\n200\ntext/html; charset=utf-8'
    "#,
    );
    let job = || Job::Web("https://docs.rs/serde/".into());
    let (r, n, _) = l.run(job(), false).await;
    assert!(r.is_err());
    assert_eq!(n, 1);
    assert!(!l.p.root.join("leido").exists());
    let (r, n, _) = l.run(job(), true).await;
    let text = r.unwrap();
    assert_eq!(n, 1);
    assert!(text.contains("Documentación") && !text.contains("oculto"));
    l.cfg.web.modo = Internet::Automatico;
    let (r, n, _) = l.run(job(), false).await;
    assert!(r.is_ok());
    assert_eq!(n, 0);
    let (r, n, _) = l.run(Job::Web("https://ejemplo.test/".into()), true).await;
    assert!(r.is_err());
    assert_eq!(n, 0);
    l.cfg.web.modo = Internet::Apagado;
    assert!(l.run(job(), true).await.0.is_err());
}
#[tokio::test]
async fn permitir_un_dominio_requiere_la_decision_del_teclado() {
    use neocat_rs::access::Setting;
    let l = Lab::make();
    let setting = Setting::internet(l.cfg.web.modo, "permitir rustdoc.ejemplo.org").unwrap();
    let (result, prompts, j) = l.run(Job::Setting(setting.clone()), false).await;
    assert!(result.is_err() && prompts == 1 && j.dominios.is_empty());
    let (result, prompts, j) = l.run(Job::Setting(setting), true).await;
    assert!(result.unwrap().contains("rustdoc.ejemplo.org"));
    assert_eq!(prompts, 1);
    assert_eq!(j.dominios.get("rustdoc.ejemplo.org"), Some(&true));
}
#[tokio::test]
async fn una_redireccion_no_se_toma_como_documentacion() {
    let mut l = Lab::make();
    l.cfg.web.bin_curl = l.fixture("curl", r#"printf 'otra página\n302\ntext/plain'"#);
    let (r, _, _) = l.run(Job::Web("https://docs.rs/".into()), true).await;
    assert!(r.unwrap_err().to_string().contains("302"));
}
#[test]
fn parar_todas_excluye_carpetas_inactivas() {
    let l = Lab::make();
    let paths = Paths {
        config: l.dir.join("neo.toml"),
        state: l.dir.join("datos"),
    };
    let otro = Project::at(&paths, &l.dir).unwrap();
    let _uno = l.p.lock().unwrap();
    let _dos = otro.lock().unwrap();
    assert_eq!(Project::stop_all(&paths).unwrap(), 2);
    assert!(l.p.take_stop() && otro.take_stop());
    drop(_dos);
    assert_eq!(Project::stop_all(&paths).unwrap(), 1);
    assert!(!otro.take_stop());
}
#[tokio::test]
async fn odd_permiso_para_exportar_y_para_copiar_a_engram() {
    let mut l = Lab::make();
    l.cfg.gentleman.automatico = true;
    let mut j = Journal::default();
    j.plan("Salida con acentos").unwrap();
    neocat_rs::odd::handle(&mut j, "tarea Exportación | Comprueba el texto en español").unwrap();
    let feature = j.feature.as_ref().unwrap();
    let path = l.p.root.join(feature.path());
    let topic = feature.topic();
    let doc = feature.document();
    l.p.persist(&j).unwrap();
    let (r, n, _) = l.run(Job::ExportOdd, false).await;
    assert!(r.is_err() && n == 1 && !path.exists());
    let (r, n, mut j) = l.run(Job::ExportOdd, true).await;
    assert!(r.is_ok() && n == 1);
    assert_eq!(fs::read_to_string(&path).unwrap(), doc);
    let (r, n, _) = l.run(Job::ExportOdd, false).await;
    assert!(r.unwrap().contains("ya está actualizado") && n == 0);
    j.progress("Ya funciona", false).unwrap();
    l.p.persist(&j).unwrap();
    let (r, n, mut j) = l.run(Job::ExportOdd, true).await;
    assert!(r.is_ok() && n == 1);
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        j.feature.as_ref().unwrap().document()
    );
    fs::write(&path, "Edición hecha por mí").unwrap();
    j.progress("Segunda edición", false).unwrap();
    l.p.persist(&j).unwrap();
    let (r, n, _) = l.run(Job::ExportOdd, true).await;
    assert!(r.is_err() && n == 0);
    assert_eq!(fs::read_to_string(&path).unwrap(), "Edición hecha por mí");
    l.cfg.gentleman.engram = true;
    l.cfg.gentleman.bin_engram = l.fixture(
        "engram",
        r#"
        [ "$1" = save ]
        [ "$4" = --topic ]
        [ "$8" = --project ]
        printf %s "$3" > memoria
        printf %s "$5" > tema
        printf %s "$9" > clave
    "#,
    );
    let (r, n, _) = l.run(Job::MirrorOdd, false).await;
    assert!(r.is_err() && n == 1 && !l.p.root.join("memoria").exists());
    let (r, n, _) = l.run(Job::MirrorOdd, true).await;
    assert!(r.is_ok() && n == 1);
    assert_eq!(
        fs::read_to_string(l.p.root.join("memoria")).unwrap(),
        j.feature.unwrap().document()
    );
    assert_eq!(fs::read_to_string(l.p.root.join("tema")).unwrap(), topic);
    assert_eq!(fs::read_to_string(l.p.root.join("clave")).unwrap(), l.p.key);
}
#[tokio::test]
async fn el_motor_respeta_el_perfil_guardado_aunque_reciba_la_configuracion_global() {
    let l = Lab::make();
    let j = Journal {
        permisos: Some(neocat_rs::access::Profile::Lectura),
        ..Default::default()
    };
    l.p.persist(&j).unwrap();
    let (result, prompts, _) = l.run(Job::Command(vec!["pwd".into()]), true).await;
    assert!(result.unwrap_err().to_string().contains("bloquea"));
    assert_eq!(prompts, 0);
}
#[tokio::test]
async fn revisar_git_usa_solo_el_proyecto_sin_guardar_el_parche() {
    let mut l = Lab::make();
    let git = |args: &[&str]| {
        let s = std::process::Command::new("git")
            .current_dir(&l.dir)
            .env_clear()
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .status()
            .unwrap();
        assert!(s.success());
    };
    git(&["init", "-q"]);
    fs::write(l.dir.join("otro.txt"), "DATO_DE_OTRO_PROYECTO").unwrap();
    fs::write(l.p.root.join("agent.env"), "DATO_PROTEGIDO").unwrap();
    fs::write(l.p.root.join("nota[1].txt"), "ANTES_EN_INDICE").unwrap();
    git(&["add", "otro.txt", "src/agent.env", "src/nota[1].txt"]);
    fs::write(l.p.root.join("nota[1].txt"), "DESPUES_EN_DIRECTORIO").unwrap();
    let mut j = Journal::default();
    j.remember("MEMORIA_DE_LA_CARPETA").unwrap();
    j.plan("OBJETIVO_PRIVADO").unwrap();
    l.p.persist(&j).unwrap();
    l.cfg.modelo.binario=l.fixture("llama",r#"
        for arg;do file=$arg;done
        grep -q 'ANTES_EN_INDICE' "$file"
        grep -q 'DESPUES_EN_DIRECTORIO' "$file"
        if grep -Eq 'DATO_PROTEGIDO|DATO_DE_OTRO_PROYECTO|MEMORIA_DE_LA_CARPETA|OBJETIVO_PRIVADO' "$file";then exit 2;fi
        echo 'Revisado'
    "#);
    let (result, n, j) = l.run(Job::ReviewGit { test: false }, true).await;
    let report = result.unwrap();
    assert!(report.contains("pruebas sin ejecutar") && report.ends_with("Revisado"));
    assert_eq!(n, 0);
    assert!(
        !serde_json::to_string(&j)
            .unwrap()
            .contains("ANTES_EN_INDICE")
    );
    assert!(j.feature.unwrap().evidence.is_empty());
    l.cfg.modelo.motor = Motor::Nvidia;
    let (result, n, _) = l.run(Job::ReviewGit { test: false }, true).await;
    assert!(result.is_err());
    assert_eq!(n, 0);
}
#[tokio::test]
async fn revision_con_pruebas_separa_salida_real_de_la_interpretacion() {
    let mut l = Lab::make();
    fs::write(
        l.p.root.join("Cargo.toml"),
        "[package]\nname=\"resta\"\nversion=\"0.1.0\"\nedition=\"2024\"\n[lib]\npath=\"lib.rs\"\n",
    )
    .unwrap();
    fs::write(
        l.p.root.join("Cargo.lock"),
        "version = 4\n[[package]]\nname = \"resta\"\nversion = \"0.1.0\"\n",
    )
    .unwrap();
    fs::write(
        l.p.root.join("lib.rs"),
        "#[test] fn resta(){assert_eq!(7+2,5);}\n",
    )
    .unwrap();
    for args in [&["init", "-q"][..], &["add", "lib.rs"][..]] {
        assert!(
            std::process::Command::new("git")
                .args(args)
                .current_dir(&l.p.root)
                .status()
                .unwrap()
                .success()
        );
    }
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg;do file=$arg;done
        grep -q 'cargo test --locked' "$file"
        if grep -q 'test result: FAILED' "$file";then echo 'Respuesta del modelo sobre el fallo'
        else echo 'Pruebas completas'; fi
    "#,
    );
    let job = || Job::ReviewGit { test: true };
    let (r, n, _) = l.run(job(), false).await;
    assert!(r.is_err() && n == 1 && !l.p.root.join("target").exists());
    let (r, n, _) = l.run(job(), true).await;
    let error = format!("{:#}", r.unwrap_err());
    assert_eq!(n, 1);
    assert!(
        error.contains("Salida · 101") && error.contains("Respuesta del modelo sobre el fallo"),
        "{error}"
    );
    fs::write(
        l.p.root.join("lib.rs"),
        "#[test] fn resta(){assert_eq!(7-2,5);}\n",
    )
    .unwrap();
    let (r, n, _) = l.run(job(), true).await;
    let report = r.unwrap();
    assert!(
        n == 1 && report.contains("Salida · 0") && report.contains("Pruebas completas"),
        "{report}"
    );
}

#[tokio::test]
async fn los_perfiles_limitan_herramientas_y_ordenes_explicitas() {
    use neocat_rs::access::Profile;
    let mut l = Lab::make();
    l.cfg.permisos = Profile::Lectura;
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"echo '{"herramienta":"crear","argumentos":{"ruta":"no","contenido":"prohibido"}}'"#,
    );
    let (r, n, _) = l.run(chat(Mode::Work), true).await;
    assert!(r.is_err() && n == 0 && !l.p.root.join("no").exists());
    for job in [Job::Undo, Job::EngramSave("no".into()), Job::ExportOdd] {
        let (r, n, _) = l.run(job, true).await;
        assert!(r.unwrap_err().to_string().contains("solo lectura") && n == 0);
    }
    l.cfg.permisos = Profile::Archivos;
    for job in [
        Job::Command(vec!["touch".into(), "no".into()]),
        Job::Gga,
        Job::GentleDoctor,
        Job::ReviewGit { test: true },
        Job::Mcp {
            server: "x".into(),
            tool: None,
        },
    ] {
        let (r, n, _) = l.run(job, true).await;
        assert!(r.unwrap_err().to_string().contains("bloquea los comandos") && n == 0);
    }
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"echo '{"herramienta":"ejecutar","argumentos":{"argv":["touch","no"]}}'"#,
    );
    let (r, n, _) = l.run(chat(Mode::Work), true).await;
    assert!(r.is_err() && n == 0 && !l.p.root.join("no").exists());
}

fn question(text: &str, mode: Mode) -> Job {
    Job::Chat {
        prompt: text.into(),
        mode,
        skill: None,
    }
}

#[tokio::test]
async fn busqueda_automatica_tiene_fuente_y_no_necesita_edicion() {
    use neocat_rs::config::Internet;
    let mut l = Lab::make();
    l.cfg.web.modo = Internet::Automatico;
    l.cfg.web.bin_curl = l.fixture(
        "curl",
        r#"
        for arg; do url=$arg; done
        [ "$url" = 'https://lite.duckduckgo.com/lite/?q=Rust+estable' ]
        echo 1 >> visitas
        printf '<p>CONTENIDO_ACTUAL</p>\n200\ntext/html\t'
    "#,
    );
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg; do file=$arg; done
        grep -q 'CONTENIDO_ACTUAL' "$file"
        grep -q '^web ·' "$file"
        ! grep -q '^ejecutar ·' "$file"
        echo 'Lo encontré.'
    "#,
    );
    let (r, n, j) = l
        .run(
            question("Busca en internet Rust estable", Mode::Read),
            false,
        )
        .await;
    let answer = r.unwrap();
    assert!(
        answer.contains("Lo encontré.")
            && answer.contains("https://lite.duckduckgo.com/lite/?q=Rust+estable")
    );
    assert_eq!(n, 0);
    assert_eq!(j.history.len(), 1);
    assert!(
        !serde_json::to_string(&j)
            .unwrap()
            .contains("CONTENIDO_ACTUAL")
    );
    assert_eq!(fs::read_to_string(l.p.root.join("visitas")).unwrap(), "1\n");
}

#[tokio::test]
async fn busqueda_directa_en_github_y_desafio_web_sin_reenvio() {
    let mut l = Lab::make();
    l.cfg.web.modo = neocat_rs::config::Internet::Automatico;
    l.cfg.web.bin_curl = l.fixture("curl", r#"
        for arg; do url=$arg; done
        echo "$url" >> visitas
        case "$url" in
            'https://api.github.com/search/repositories?q=engram&per_page=5')
            printf '{"items":[{"html_url":"https://github.com/ejemplo/engram","description":"MEMORIA_REAL"}]}\n200\napplication/json; charset=utf-8\t';;
            'https://lite.duckduckgo.com/lite/?q=engram')
            printf '<form id="challenge-form"></form>\n202\ntext/html\t';;
            *) exit 1;;
        esac
    "#);
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg; do file=$arg; done
        grep -q 'MEMORIA_REAL' "$file"
        grep -q 'enlaces exactos que devolvió GitHub' "$file"
        grep -A 1 '^Petición actual del usuario' "$file" | grep -q 'Busca en GitHub engram'
        echo 'Es una memoria'
    "#,
    );
    let (answer, count, _) = l
        .run(question("Busca en GitHub engram", Mode::Read), false)
        .await;
    assert!(
        answer
            .unwrap()
            .contains("https://api.github.com/search/repositories")
    );
    assert_eq!(count, 0);
    let (error, count, _) = l
        .run(question("Busca en internet engram", Mode::Read), false)
        .await;
    assert!(error.unwrap_err().to_string().contains("DuckDuckGo"));
    assert_eq!(count, 0);
    assert_eq!(
        fs::read_to_string(l.p.root.join("visitas"))
            .unwrap()
            .lines()
            .count(),
        2
    );
}

#[tokio::test]
async fn la_web_reintenta_solo_un_limite_breve_y_autorizado_de_github() {
    use neocat_rs::config::Internet;
    let mut l = Lab::make();
    let github = || Job::Web("github: engram".into());
    l.cfg.web.bin_curl = l.fixture("curl", r#"
        echo intento >> intentos
        if [ -e denegado ]; then
            printf '{"message":"Forbidden"}\n403\napplication/json\t\t5\t\t'
        elif [ -e espera ]; then
            printf '{"message":"Rate limit"}\n429\napplication/json\t\t5\t600\t'
        elif [ -e segundo ]; then
            printf '{"items":[{"html_url":"https://github.com/ejemplo/engram"}]}\n200\napplication/json\t\t1\t\t'
        else
            touch segundo
            printf '{"message":"Rate limit"}\n403\napplication/json\t\t3\t1\t'
        fi
    "#);
    let attempts = || {
        fs::read_to_string(l.p.root.join("intentos"))
            .unwrap()
            .lines()
            .count()
    };
    let (r, n, _) = l.run(github(), true).await;
    assert!(r.unwrap_err().to_string().contains("limitó"));
    assert_eq!((attempts(), n), (1, 1));
    fs::remove_file(l.p.root.join("segundo")).unwrap();
    l.cfg.web.modo = Internet::Automatico;
    let (r, n, _) = l.run(github(), false).await;
    assert!(r.unwrap().contains("github.com/ejemplo/engram"));
    assert_eq!((attempts(), n), (3, 0));
    fs::write(l.p.root.join("espera"), "").unwrap();
    let (r, n, _) = l.run(github(), false).await;
    assert!(r.unwrap_err().to_string().contains("600 s"));
    assert_eq!((attempts(), n), (4, 0));
    fs::write(l.p.root.join("denegado"), "").unwrap();
    let (r, n, _) = l.run(github(), false).await;
    assert!(r.unwrap_err().to_string().contains("denegó"));
    assert_eq!((attempts(), n), (5, 0));
}

#[tokio::test]
async fn web_revalida_redirecciones_y_pide_cada_permiso() {
    let mut l = Lab::make();
    l.cfg.web.bin_curl = l.fixture(
        "curl",
        r#"
        for arg; do url=$arg; done
        echo "$url" >> visitas
        case "$url" in
          https://docs.rs/rust) printf 'texto descartado\n301\ntext/html\thttps://docs.rs/rust/' ;;
          https://docs.rs/rust/) printf 'RUST_FINAL\n200\ntext/plain\t' ;;
          *) printf 'otro origen\n302\ntext/html\thttps://github.com/' ;;
        esac
    "#,
    );
    let (r, n, _) = l.run(Job::Web("https://docs.rs/rust".into()), true).await;
    let out = r.unwrap();
    assert!(
        out.contains("RUST_FINAL")
            && out.contains("https://docs.rs/rust/")
            && !out.contains("descartado")
    );
    assert_eq!(n, 2);
    let (r, n, _) = l.run(Job::Web("https://docs.rs/".into()), true).await;
    assert!(r.is_err() && n == 1);
    assert!(
        !fs::read_to_string(l.p.root.join("visitas"))
            .unwrap()
            .contains("github.com")
    );
}

#[tokio::test]
async fn una_consulta_sin_internet_y_una_revision_no_contactan_la_web() {
    use neocat_rs::config::Internet;
    let mut l = Lab::make();
    l.cfg.web.bin_curl = l.fixture("curl", "touch contacto");
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg; do file=$arg; done
        if grep -q '^web ·' "$file";then exit 8;fi
        echo 'Sin red'
    "#,
    );
    for (m, web) in [
        (Mode::Read, Internet::Apagado),
        (Mode::Review, Internet::Automatico),
    ] {
        l.cfg.web.modo = web;
        let (r, n, _) = l
            .run(question("Busca en internet Rust estable", m), true)
            .await;
        assert!(r.unwrap().contains("Sin red") && n == 0);
    }
    assert!(!l.p.root.join("contacto").exists());
}

#[tokio::test]
async fn web_directa_admite_reformular_y_seguir_la_misma_fuente_sin_conceder_comandos() {
    use neocat_rs::config::Internet;
    let mut l = Lab::make();
    l.cfg.web.modo = Internet::Directo;
    l.cfg.web.bin_curl = l.fixture("curl", r#"
        for url; do :; done
        echo "$url" >> visitas
        case "$url" in
          'https://lite.duckduckgo.com/lite/?q=Rust') printf 'PRIMERA_FUENTE\n200\ntext/plain' ;;
          'https://lite.duckduckgo.com/lite/?q=Rust+estable') printf 'OTRA_BUSQUEDA\n200\ntext/plain' ;;
          'https://docs.rs/rust') printf '\n302\ntext/plain\thttps://docs.rs/rust/' ;;
          'https://docs.rs/rust/') printf 'ULTIMA_FUENTE\n200\ntext/plain' ;;
          *) exit 4 ;;
        esac
    "#);
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for file; do :; done
        grep -q PRIMERA_FUENTE "$file"
        if grep -q ULTIMA_FUENTE "$file"; then echo 'Respuesta con fuentes'
        elif grep -q OTRA_BUSQUEDA "$file"; then
            echo '{"herramienta":"web","argumentos":{"consulta":"https://docs.rs/rust"}}'
        else
            echo '{"herramienta":"web","argumentos":{"consulta":"Rust estable"}}'
        fi
    "#,
    );
    let (r, n, j) = l
        .run(question("Busca en internet Rust", Mode::Read), false)
        .await;
    let reply = r.unwrap();
    assert_eq!(n, 0);
    assert!(reply.contains("Respuesta con fuentes") && reply.contains("https://docs.rs/rust/"));
    assert_eq!(j.history.len(), 1);
    assert_eq!(
        fs::read_to_string(l.p.root.join("visitas"))
            .unwrap()
            .lines()
            .count(),
        4
    );
    let (r, n, _) = l
        .run(Job::Command(vec!["touch".into(), "ejecuto".into()]), false)
        .await;
    assert!(r.unwrap_err().is::<neocat_rs::agent::Declined>() && n == 1);
    assert!(!l.p.root.join("ejecuto").exists());
}

#[tokio::test]
async fn web_directa_con_pausa_o_nvidia_usa_solo_el_lector_y_respeta_la_carpeta() {
    use neocat_rs::config::Internet;
    let mut l = Lab::make();
    l.cfg.modelo.modo_local = LocalMode::Pausa;
    let helper = l.fixture("prohibido", r#"touch "$0.iniciado"; exit 1"#);
    l.cfg.modelo.binario = helper.clone();
    l.cfg.modelo.tokenizador = Some(helper.clone());
    l.cfg.gentleman.bin_engram = helper;
    l.cfg.gentleman.engram = true;
    l.cfg.gentleman.automatico = true;
    l.cfg.web.bin_curl = l.fixture(
        "curl",
        r#"
        for url; do :; done
        echo "$url" >> visitas
        [ "$url" = 'https://lite.duckduckgo.com/lite/?q=Rust' ]
        printf 'RESPUESTA_WEB\n200\ntext/plain'
    "#,
    );
    let mut journal = l.p.journal().unwrap();
    journal.internet = Some(Internet::Directo);
    l.p.persist(&journal).unwrap();
    for motor in [Motor::Auto, Motor::Servidor, Motor::Gguf, Motor::Nvidia] {
        l.cfg.modelo.motor = motor;
        for mode in [Mode::Work, Mode::Read] {
            let (r, n, j) = l.run(question("Busca Rust en internet", mode), false).await;
            assert!(r.unwrap().contains("RESPUESTA_WEB") && n == 0);
            assert!(j.history.is_empty() && !j.notebook.pending && j.feature.is_none());
        }
    }
    l.cfg.modelo.motor = Motor::Auto;
    for job in [
        question("Busca en internet Rust", Mode::Review),
        question("Hola", Mode::Work),
        question("No busques en internet Rust", Mode::Read),
    ] {
        let (r, n, _) = l.run(job, true).await;
        assert!(r.unwrap_err().to_string().contains("pausa") && n == 0);
    }
    l.cfg.web.modo = Internet::Directo;
    journal.internet = Some(Internet::Apagado);
    l.p.persist(&journal).unwrap();
    let (r, n, _) = l
        .run(question("Busca en internet Rust", Mode::Read), false)
        .await;
    assert!(r.is_err() && n == 0);
    assert_eq!(
        fs::read_to_string(l.p.root.join("visitas"))
            .unwrap()
            .lines()
            .count(),
        8
    );
    assert!(!l.dir.join("prohibido.iniciado").exists());
}

#[tokio::test]
async fn web_directa_bloquea_datos_privados_y_destinos_fuera_de_la_lista_sin_preguntar() {
    use neocat_rs::config::Internet;
    let mut l = Lab::make();
    l.cfg.web.modo = Internet::Directo;
    l.cfg.web.bin_curl = l.fixture(
        "curl",
        r#"
        for url; do :; done
        echo "$url" >> visitas
        printf '\n302\ntext/html\thttps://github.com/'
    "#,
    );
    for input in [
        "token=credencial",
        "/home/ejemplo/notas",
        "correo@ejemplo.test",
        "https://docs.rs/?%74oken=falso",
        "https://fuera.test/",
        "http://docs.rs/",
    ] {
        let (r, n, _) = l.run(Job::Web(input.into()), true).await;
        assert!(r.is_err() && n == 0, "{input}");
    }
    assert!(!l.p.root.join("visitas").exists());
    let (r, n, _) = l.run(Job::Web("https://docs.rs/".into()), true).await;
    assert!(r.unwrap_err().to_string().contains("cambia de dominio") && n == 0);
    assert_eq!(
        fs::read_to_string(l.p.root.join("visitas")).unwrap(),
        "https://docs.rs/\n"
    );
}

#[tokio::test]
async fn web_automatica_no_envia_datos_del_proyecto_sugeridos_por_el_modelo() {
    use neocat_rs::config::Internet;
    let mut l = Lab::make();
    l.cfg.web.modo = Internet::Automatico;
    l.cfg.web.bin_curl = l.fixture("curl", "touch contacto");
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"echo '{"herramienta":"web","argumentos":{"consulta":"dato-del-proyecto"}}'"#,
    );
    let (r, n, _) = l.run(chat(Mode::Work), false).await;
    assert!(r.unwrap_err().is::<neocat_rs::agent::Declined>() && n == 1);
    assert!(!l.p.root.join("contacto").exists());
}

#[tokio::test]
async fn memoria_automatica_guarda_hechos_y_reintenta_sin_copiar_contenido() {
    let mut l = Lab::make();
    l.cfg.gentleman.automatico = true;
    l.cfg.gentleman.engram = true;
    l.cfg.gentleman.bin_engram = l.fixture(
        "engram",
        r#"
        case "$1" in
          context) echo 'Recuerdo de Engram';;
          save)
            [ "$4" = --topic ] && [ "$5" = neo/actividad ] && [ "$8" = --project ]
            test -f habilitado || exit 3
            echo "$9" >> claves
            printf '%s' "$3" > resumen;;
          *) exit 2;;
        esac
    "#,
    );
    l.cfg.modelo.binario = l.fixture("llama", r#"
        for arg; do file=$arg; done
        grep -q 'Recuerdo de Engram' "$file"
        if grep -q 'Guardado · saludo.txt' "$file"; then echo 'RESPUESTA_PRIVADA'
        else echo '{"herramienta":"crear","argumentos":{"ruta":"saludo.txt","contenido":"CODIGO_PRIVADO"}}'
        fi
    "#);
    let (r, n, j) = l.run(question("PETICION_PRIVADA", Mode::Work), true).await;
    assert_eq!(r.unwrap(), "RESPUESTA_PRIVADA");
    assert_eq!(n, 1);
    assert!(j.notebook.pending && j.notebook.report().contains("saludo.txt"));
    assert!(!l.p.root.join("resumen").exists());
    fs::write(l.p.root.join("habilitado"), "").unwrap();
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg; do file=$arg; done
        grep -q 'Actividad reciente' "$file"
        echo 'ok'
    "#,
    );
    let (r, _, _) = l.run(chat(Mode::Read), false).await;
    r.unwrap();
    assert!(!l.p.root.join("resumen").exists());
    let (r, n, j) = l.run(chat(Mode::Work), false).await;
    assert_eq!(r.unwrap(), "ok");
    assert_eq!(n, 0);
    assert!(!j.notebook.pending);
    let text = fs::read_to_string(l.p.root.join("resumen")).unwrap();
    assert!(text.contains("saludo.txt") && !text.contains("PRIVAD"));
    l.run(chat(Mode::Work), false).await.0.unwrap();
    assert_eq!(
        fs::read_to_string(l.p.root.join("claves")).unwrap(),
        format!("{}\n", l.p.key)
    );
    let (r, n, _) = l
        .run(
            Job::Command(vec!["printf".into(), "SALIDA_PRIVADA".into()]),
            true,
        )
        .await;
    r.unwrap();
    assert_eq!(n, 1);
    let text = fs::read_to_string(l.p.root.join("resumen")).unwrap();
    assert!(text.contains("salida 0") && !text.contains("PRIVAD"));
}

#[tokio::test]
async fn memoria_automatica_solo_acepta_evidencia_exitosa() {
    let mut l = Lab::make();
    l.cfg.gentleman.automatico = true;
    let mut j = Journal::default();
    j.plan("Objetivo").unwrap();
    l.p.persist(&j).unwrap();
    let (r, n, j) = l.run(Job::Command(vec!["false".into()]), true).await;
    assert!(r.is_err() && n == 1);
    assert!(j.feature.unwrap().evidence.is_empty());
    assert!(j.notebook.report().contains("salida 1"));
    assert!(!j.notebook.pending);
    let (_, _, j) = l.run(Job::Command(vec!["true".into()]), false).await;
    assert!(!j.notebook.report().contains("salida 0"));
}

#[tokio::test]
async fn memoria_del_agente_busca_en_su_proyecto_y_pide_permiso_para_una_nota() {
    let mut l = Lab::make();
    l.cfg.gentleman.engram = true;
    l.cfg.gentleman.bin_engram = l.fixture(
        "engram",
        r#"
        case "$1" in
            context) echo contexto;;
            search) [ "$2" = teclado ] && [ "$3" = --project ];echo "$4" > clave;echo ACUERDO_F9;;
            save) touch guardada;echo 'OK';;
            *) exit 2;;
        esac
    "#,
    );
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg; do file=$arg; done
        if grep -q 'ACUERDO_F9' "$file";then echo 'Usa F9'
        else echo '{"herramienta":"memoria_buscar","argumentos":{"texto":"teclado"}}'
        fi
    "#,
    );
    let (r, n, _) = l.run(chat(Mode::Read), false).await;
    assert_eq!(r.unwrap(), "Usa F9");
    assert_eq!(n, 0);
    assert_eq!(
        fs::read_to_string(l.p.root.join("clave")).unwrap().trim(),
        l.p.key
    );
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"echo '{"herramienta":"memoria_guardar","argumentos":{"texto":"Prueba"}}'"#,
    );
    let (r, n, _) = l.run(chat(Mode::Read), true).await;
    assert!(r.is_err() && n == 0);
    let (r, n, _) = l.run(chat(Mode::Work), false).await;
    assert!(r.is_err() && n == 1);
    assert!(!l.p.root.join("guardada").exists());
}

#[tokio::test]
async fn plan_automatico_explora_conserva_la_solicitud_y_no_precertifica() {
    let mut l = Lab::make();
    l.cfg.gentleman.automatico = true;
    fs::write(l.p.root.join("saludo.txt"), "ANTES").unwrap();
    l.cfg.modelo.binario = l.fixture("llama", r#"
        for arg; do file=$arg; done
        grep -q 'usa planificar cuando te pidan un plan' "$file" || exit 3
        grep -q '^planificar · .*si te piden un plan' "$file" || exit 4
        if grep -q 'Guardado · saludo.txt' "$file"; then echo Listo
        elif grep -q 'Plan registrado' "$file"; then
            echo '{"herramienta":"editar","argumentos":{"ruta":"saludo.txt","original":"ANTES","nuevo":"DESPUÉS"}}'
        elif grep -q '1 | ANTES' "$file"; then
            echo '{"herramienta":"planificar","argumentos":{"tareas":["Actualizar saludo | Buscar DESPUÉS","Verificar salida | Probar la aplicación"]}}'
        else echo '{"herramienta":"leer","argumentos":{"ruta":"saludo.txt"}}'
        fi
    "#);
    let prompt = "Haz un plan de dos tareas antes de ajustar el saludo y validar sus acentos";
    let (r, n, j) = l.run(question(prompt, Mode::Work), false).await;
    assert!(r.is_err() && n == 1 && j.feature.is_none());
    let (r, n, mut j) = l.run(question(prompt, Mode::Work), true).await;
    assert_eq!(r.unwrap(), "Listo");
    assert_eq!(n, 1);
    let feature = j.feature.as_ref().unwrap();
    assert_eq!(feature.goal, prompt);
    assert_eq!(feature.tasks.len(), 2);
    assert!(feature.steps[0].contains("saludo.txt") && feature.evidence.is_empty());
    assert!(!l.p.root.join("odd").exists());
    assert!(j.close().is_err());
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg; do file=$arg; done
        if grep -qE '^planificar ·|usa planificar cuando' "$file"; then exit 4; fi
        grep -q 'Actualizar saludo' "$file"
        echo Retomado
    "#,
    );
    let (r, _, j) = l.run(chat(Mode::Work), true).await;
    assert_eq!(r.unwrap(), "Retomado");
    assert_eq!(j.feature.unwrap().goal, prompt);
}

#[tokio::test]
async fn qwen_reintenta_una_vez_sin_completar_ni_autorizar_una_accion_rota() {
    let mut l = Lab::make();
    let file = l.p.root.join("nota");
    fs::write(&file, "Antes").unwrap();
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg; do file=$arg; done
        echo intento >> "$0.log"
        if grep -q 'PROPUESTA_ROTA' "$file"; then exit 6; fi
        if grep -q 'JSON incompleto' "$file"; then
            echo '{"herramienta":"editar","argumentos":{"ruta":"nota","original":"Antes","nuevo":"Después"}}'
        else
            echo '{"argumentos":{"ruta":"PROPUESTA_ROTA","herramienta":"editar"}'
        fi
        "#,
    );
    let (r, n, j) = l.run(chat(Mode::Work), false).await;
    assert!(r.is_err() && n == 1 && j.changes.is_empty());
    assert_eq!(fs::read_to_string(&file).unwrap(), "Antes");
    assert_eq!(
        fs::read_to_string(l.dir.join("llama.log"))
            .unwrap()
            .lines()
            .count(),
        2
    );

    l.cfg.modelo.binario = l.fixture(
        "incompleto",
        r#"echo intento >> "$0.log"
        echo '{"herramienta":"editar","argumentos":'"#,
    );
    let (r, n, _) = l.run(chat(Mode::Work), true).await;
    assert!(r.unwrap_err().to_string().contains("JSON incompleta"));
    assert_eq!(n, 0);
    assert_eq!(
        fs::read_to_string(l.dir.join("incompleto.log"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    assert_eq!(fs::read_to_string(file).unwrap(), "Antes");
}

#[tokio::test]
async fn un_plan_no_reemplaza_la_exploracion_ni_nace_en_consulta() {
    let mut l = Lab::make();
    l.cfg.gentleman.automatico = true;
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"echo '{"herramienta":"planificar","argumentos":{"tareas":["Tarea | Revisar"]}}'"#,
    );
    for mode in [Mode::Read, Mode::Review, Mode::Work] {
        let (r, n, j) = l.run(chat(mode), true).await;
        assert!(r.is_err() && n == 0 && j.feature.is_none());
    }
}

#[tokio::test]
async fn pausa_local_corta_el_turno_antes_de_la_web_el_tokenizador_y_engram() {
    use neocat_rs::{config::Internet, model};
    let mut l = Lab::make();
    l.cfg.modelo.modo_local = LocalMode::Pausa;
    // None of the local helpers should see the message, even when the
    // project enables automatic browsing or a review requests cargo test.
    let helper = l.fixture("ayudante", r#"touch "$0.iniciado"; exit 1"#);
    l.cfg.modelo.binario = helper.clone();
    l.cfg.modelo.tokenizador = Some(helper.clone());
    l.cfg.web.bin_curl = helper.clone();
    l.cfg.gentleman.bin_engram = helper.clone();
    l.cfg.gentleman.bin_gga = helper;
    l.cfg.web.modo = Internet::Automatico;
    l.cfg.gentleman.engram = true;
    l.cfg.gentleman.automatico = true;
    l.cfg.ui.auto_ediciones = true;
    for motor in [Motor::Auto, Motor::Servidor, Motor::Gguf] {
        l.cfg.modelo.motor = motor;
        assert!(!l.cfg.starts_with_edits());
        assert!(
            model::health(&l.cfg)
                .await
                .unwrap_err()
                .to_string()
                .contains("pausa")
        );
        let direct = model::complete(&l.cfg, &l.p.state, &[], &[], |_| panic!()).await;
        assert!(direct.err().unwrap().to_string().contains("pausa"));
        for job in [
            Job::Chat {
                mode: Mode::Work,
                prompt: "Busca en GitHub engram".into(),
                skill: None,
            },
            Job::Chat {
                mode: Mode::Read,
                prompt: "x".repeat(50_000),
                skill: None,
            },
            chat(Mode::Review),
            Job::ReviewGit { test: true },
            Job::Gga,
        ] {
            let (res, permissions, j) = l.run(job, true).await;
            assert!(res.unwrap_err().to_string().contains("pausa"));
            assert_eq!(permissions, 0);
            assert!(j.history.is_empty() && !j.notebook.pending);
        }
    }
    assert!(!l.dir.join("ayudante.iniciado").exists());
    assert!(!l.p.state.join("diario.json").exists());
    assert!(!l.p.status().unwrap().activo);
}

#[tokio::test]
async fn hibrido_detecta_cuda_una_vez_usa_gguf_y_mantiene_el_tokenizador_en_cpu() {
    let mut l = Lab::make();
    l.cfg.modelo.modo_local = LocalMode::Hibrido;
    l.cfg.modelo.motor = Motor::Auto;
    l.cfg.modelo.contexto = 131072;
    l.cfg.modelo.max_tokens = 32768;
    l.cfg.modelo.limite_pasos = 32;
    l.cfg.modelo.binario = l.fixture("cpu", "exit 99");
    l.cfg.modelo.binario_gpu = Some(l.fixture(
        "gpu",
        r#"
        if [ "$*" = '--offline --list-devices' ]; then
            echo prueba >> "$0.veces"
            printf 'Available devices:\n  CUDA0: NVIDIA Test (12288 MiB, 9000 MiB free)\n'
            exit 0
        fi
        [ "$OMP_NUM_THREADS" -le 4 ]
        [ "$OMP_WAIT_POLICY" = PASSIVE ]
        case " $* " in *" --device none "*|*" --gpu-layers 0 "*|*" --show-count "*) exit 1 ;; esac
        case " $* " in *" --fit on --fit-target 3072 --no-repack "*) ;; *) exit 2 ;; esac
        case " $* " in *" --ctx-size 16384 "*) ;; *) exit 3 ;; esac
        case " $* " in *" -n 4096 "*) ;; *) exit 4 ;; esac
        case " $* " in *" -b 256 -ub 128 "*) ;; *) exit 5 ;; esac
        case " $* " in *" -fa on -ctk q8_0 -ctv q8_0 "*) ;; *) exit 6 ;; esac
        [ -f conteo ]
        rm conteo
        if [ -f paso ]; then echo 'Respuesta local'; else
            touch paso
            echo '{"herramienta":"listar","argumentos":{}}'
        fi
    "#,
    ));
    l.cfg.modelo.tokenizador = Some(l.fixture(
        "contador",
        r#"
        [ "$CUDA_VISIBLE_DEVICES" = "-1" ]
        case " $* " in *" --device none --gpu-layers 0 --fit off "*) ;; *) exit 7 ;; esac
        touch conteo
        echo 'Total number of tokens: 7200'
    "#,
    ));
    let (r, n, j) = l
        .run(question(&"dato ".repeat(2500), Mode::Read), false)
        .await;
    assert_eq!(r.unwrap(), "Respuesta local");
    assert_eq!(n, 0);
    assert_eq!(
        fs::read_to_string(l.dir.join("gpu.veces")).unwrap(),
        "prueba\n"
    );
    assert!(!j.history[0].remote && j.history[0].activity.iter().any(|s| s.contains("CUDA0")));
    assert!(l.cfg.modelo.hybrid());
    assert_eq!(l.cfg.modelo.step_limit(), 8);
    assert_eq!(l.cfg.model_name(), "qwen3.6");
    assert_eq!(l.cfg.modelo.display_name(), "Qwen 3.6");
    l.cfg.modelo.motor = Motor::Servidor;
    for job in [chat(Mode::Read), Job::Gga] {
        assert!(
            l.run(job, true)
                .await
                .0
                .unwrap_err()
                .to_string()
                .contains("modo híbrido")
        );
    }
}

#[tokio::test]
async fn hibrido_sin_cuda_acota_cpu_y_no_reintenta_una_generacion_fallida() {
    let mut l = Lab::make();
    l.cfg.modelo.modo_local = LocalMode::Hibrido;
    l.cfg.modelo.motor = Motor::Auto;
    l.cfg.modelo.contexto = 131072;
    l.cfg.modelo.max_tokens = 32768;
    l.cfg.modelo.binario = l.fixture(
        "cpu",
        r#"
        [ "$CUDA_VISIBLE_DEVICES" = "-1" ]
        [ "$OMP_NUM_THREADS" -le 2 ]
        case " $* " in *" --device none --gpu-layers 0 --fit off "*) ;; *) exit 1 ;; esac
        case " $* " in *" --ctx-size 8192 "*) ;; *) exit 2 ;; esac
        case " $* " in *" -n 2048 "*) ;; *) exit 3 ;; esac
        echo cpu >> veces
        echo 'Respuesta CPU'
    "#,
    );
    let probe = l.fixture(
        "gpu",
        r#"
        if [ "$*" = '--offline --list-devices' ]; then
            echo 'CUDA init: error' >&2
            echo 'Available devices:'
            echo '  (none)'
            exit 0
        fi
        exit 1
    "#,
    );
    l.cfg.modelo.binario_gpu = Some(probe.clone());
    for binary in [probe, l.dir.join("faltante")] {
        l.cfg.modelo.binario_gpu = Some(binary);
        let (r, n, j) = l.run(chat(Mode::Work), false).await;
        assert_eq!(r.unwrap(), "Respuesta CPU");
        assert_eq!(n, 0);
        assert!(
            j.history
                .last()
                .unwrap()
                .activity
                .iter()
                .any(|s| s.contains("No detecté CUDA"))
        );
    }
    l.cfg.modelo.binario_gpu = Some(l.fixture(
        "cuda",
        r#"
        touch "$0.iniciado"
        if [ "$*" = '--offline --list-devices' ]; then
            echo '  CUDA0: GPU de prueba' >&2
            exit 0
        fi
        exit 33
    "#,
    ));
    l.cfg.modelo.motor = Motor::Gguf;
    assert_eq!(
        l.run(chat(Mode::Read), false).await.0.unwrap(),
        "Respuesta CPU"
    );
    assert!(!l.dir.join("cuda.iniciado").exists());
    l.cfg.modelo.motor = Motor::Auto;
    let (r, n, j) = l.run(chat(Mode::Read), false).await;
    assert!(r.unwrap_err().to_string().contains("33") && n == 0 && j.history.len() == 3);
    assert_eq!(
        fs::read_to_string(l.p.state.join("veces")).unwrap(),
        "cpu\ncpu\ncpu\n"
    );
}

#[tokio::test]
async fn cpu_usa_gguf_y_tokenizador_acotados_sin_ajuste_de_gpu() {
    use neocat_rs::model::context_report;
    let mut l = Lab::make();
    l.cfg.modelo.modo_local = LocalMode::Cpu;
    l.cfg.modelo.contexto = 131072;
    l.cfg.modelo.max_tokens = 32768;
    l.cfg.modelo.limite_pasos = 32;
    l.cfg.modelo.hilos_maximos = Some(8);
    let helper = l.fixture("motor", r#"
        [ "$CUDA_VISIBLE_DEVICES" = "-1" ]
        [ "$OMP_NUM_THREADS" -le 2 ]
        [ "$OMP_NUM_THREADS" = "$OMP_THREAD_LIMIT" ]
        [ "$OMP_WAIT_POLICY" = PASSIVE ]
        [ "$GOMP_SPINCOUNT" = 0 ]
        case " $* " in *" --device none --gpu-layers 0 --fit off --no-kv-offload --no-op-offload --no-repack "*) ;; *) exit 2 ;; esac
        case " $* " in *" --fit on "*|*" --fit-target "*) exit 3 ;; esac
        case " $* " in
            *" --show-count "*)
                touch conteo
                echo 'Total number of tokens: 4200' ;;
            *)
                [ -f conteo ]
                case " $* " in *" --ctx-size 8192 "*) ;; *) exit 4 ;; esac
                case " $* " in *" -n 2048 "*) ;; *) exit 5 ;; esac
                case " $* " in *" -b 256 -ub 128 "*) ;; *) exit 6 ;; esac
                case " $* " in *" -t $OMP_NUM_THREADS -tb $OMP_NUM_THREADS "*) ;; *) exit 7 ;; esac
                rm conteo
                echo 'Respuesta CPU' ;;
        esac
    "#);
    l.cfg.modelo.binario = helper.clone();
    l.cfg.modelo.tokenizador = Some(helper);
    for motor in [Motor::Auto, Motor::Gguf] {
        l.cfg.modelo.motor = motor;
        let report = context_report(&l.cfg, &Journal::default());
        for item in [
            "Modo CPU",
            "8192 tokens",
            "5120 tokens",
            "2048 tokens",
            "Acciones por turno · 6",
        ] {
            assert!(report.contains(item), "{report}");
        }
        assert!(!report.contains("131072"));
        let job = Job::Chat {
            mode: Mode::Read,
            prompt: "dato ".repeat(1800),
            skill: None,
        };
        let (res, n, _) = l.run(job, false).await;
        assert_eq!(res.unwrap(), "Respuesta CPU");
        assert_eq!(n, 0);
    }
    l.cfg.modelo.motor = Motor::Servidor;
    for job in [chat(Mode::Read), Job::Gga] {
        assert!(
            l.run(job, false)
                .await
                .0
                .unwrap_err()
                .to_string()
                .contains("modo CPU")
        );
    }
    assert!(
        !fs::read_dir(&l.p.state)
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with(".consulta-"))
    );
}

#[tokio::test]
async fn salida_vacia_del_proceso_no_se_confunde_con_razonamiento_truncado() {
    let mut l = Lab::make();
    l.cfg.modelo.modo_local = LocalMode::Cpu;
    l.cfg.modelo.pensar = true;
    l.cfg.modelo.binario = l.fixture("vacio", "exit 0");
    let (res, _, j) = l.run(chat(Mode::Work), true).await;
    assert!(res.unwrap_err().to_string().contains("no produjo texto"));
    assert!(j.history.is_empty());
}

#[tokio::test]
async fn el_ahorro_del_gguf_conserva_la_ventana_y_respeta_el_limite_de_hilos() {
    let mut lab = Lab::make();
    lab.cfg.modelo.contexto = 131072;
    lab.cfg.modelo.max_tokens = 32768;
    lab.cfg.modelo.binario = lab.fixture(
        "llama",
        r#"
        case " $* " in *" --ctx-size 131072 "*) ;; *) exit 2 ;; esac
        case " $* " in *" -n 32768 "*) ;; *) exit 3 ;; esac
        case " $* " in
            *" --no-repack "*)
                case " $* " in *" -t 1 -tb 1 "*) ;; *) exit 4 ;; esac
                echo Ahorro ;;
            *) echo Normal ;;
        esac
        "#,
    );
    assert_eq!(lab.run(chat(Mode::Read), false).await.0.unwrap(), "Normal");
    lab.cfg.modelo.ahorrar_memoria = true;
    lab.cfg.modelo.hilos_maximos = Some(1);
    assert_eq!(lab.run(chat(Mode::Read), false).await.0.unwrap(), "Ahorro");
    lab.cfg.modelo.hilos_maximos = Some(0);
    assert!(lab.cfg.validate().is_err());
}

#[tokio::test]
async fn gguf_usa_la_ventana_real_y_una_peticion_larga_sin_perder_el_inicio() {
    use neocat_rs::store::Turn;
    let mut l = Lab::make();
    l.cfg.modelo.contexto = 131072;
    l.cfg.modelo.max_tokens = 32768;
    l.cfg.modelo.limite_pasos = 32;
    let mut j = Journal::default();
    for i in 1..=12 {
        j.history.push(Turn {
            user: format!("Turno anterior {i}"),
            reply: format!(
                "{} Marca al final de la respuesta {i}",
                "dato ".repeat(2000)
            ),
            remote: false,
            time: 0,
            activity: vec![],
        });
    }
    l.p.persist(&j).unwrap();
    l.cfg.modelo.tokenizador = Some(l.fixture(
        "tokenizador",
        r#"
        for arg;do file=$arg;done
        [ "$(wc -c < "$file")" -gt 92000 ]
        grep -q 'Marca al final de la respuesta 1<' "$file"
        touch contado
        echo 'Total number of tokens: 45000'
    "#,
    ));
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        [ -f contado ]
        case " $* " in *" --ctx-size 131072 "*) ;; *) exit 2 ;; esac
        case " $* " in *" -n 32768 "*) ;; *) exit 3 ;; esac
        for arg;do file=$arg;done
        grep -q 'Marca al final de la respuesta 1<' "$file"
        grep -q 'TAREA-AL-PRINCIPIO' "$file"
        grep -q 'TAREA-AL-FINAL' "$file"
        echo 'Leí todo'
    "#,
    );
    let prompt = format!(
        "TAREA-AL-PRINCIPIO {} TAREA-AL-FINAL",
        "texto ".repeat(6000)
    );
    let (r, n, after) = l
        .run(
            Job::Chat {
                prompt: prompt.clone(),
                mode: Mode::Read,
                skill: None,
            },
            false,
        )
        .await;
    assert_eq!(r.unwrap(), "Leí todo");
    assert_eq!(n, 0);
    assert_eq!(after.history.len(), 13);
    assert_eq!(after.history[12].user, prompt);
    assert!(fs::read_dir(&l.p.state).unwrap().all(|p| {
        !p.unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".consulta-")
    }));
}

#[tokio::test]
async fn la_primera_lectura_de_engram_distingue_carpeta_nueva_y_fallo_real() {
    let mut l = Lab::make();
    l.cfg.gentleman.engram = true;
    l.cfg.gentleman.bin_engram = l.fixture(
        "engram",
        r#"
        [ "${ENGRAM_NO_UPDATE_CHECK:-}" = "1" ] || exit 2
        for arg;do key=$arg;done
        echo "engram: unknown project: $key" >&2
        exit 1
    "#,
    );
    for action in [Memory::Context, Memory::Search("primera")] {
        let text = gentle::engram(&l.cfg, &l.p, action).await.unwrap();
        assert!(text.contains("Todavía no hay recuerdos"));
    }
    assert!(
        gentle::engram(&l.cfg, &l.p, Memory::Save("prueba"))
            .await
            .is_err()
    );
    l.cfg.gentleman.bin_engram = l.fixture(
        "roto",
        "echo 'engram: unknown project: otra-clave' >&2; exit 1",
    );
    assert!(gentle::engram(&l.cfg, &l.p, Memory::Context).await.is_err());
}

#[tokio::test]
async fn la_ventana_grande_permite_leer_y_revisar_sin_cortar_el_parche() {
    let mut l = Lab::make();
    l.cfg.modelo.contexto = 131072;
    l.cfg.modelo.max_tokens = 32768;
    let path = l.p.root.join("catalogo.txt");
    fs::write(&path, "Original.\n").unwrap();
    for args in [&["init", "-q"][..], &["add", "catalogo.txt"]] {
        assert!(
            std::process::Command::new("git")
                .current_dir(&l.p.root)
                .args(args)
                .status()
                .unwrap()
                .success()
        );
    }
    fs::write(
        &path,
        format!(
            "{}REFERENCIA_FINAL\n",
            "Una línea de prueba entre muchas.\n".repeat(1050)
        ),
    )
    .unwrap();
    l.cfg.modelo.binario = l.fixture(
        "llama",
        r#"
        for arg;do file=$arg;done
        if grep -q 'REFERENCIA_FINAL' "$file"; then echo 'Recibido'; else
          echo '{"herramienta":"leer","argumentos":{"ruta":"catalogo.txt","cantidad":1200}}'
        fi
    "#,
    );
    let (read, n, _) = l.run(chat(Mode::Read), false).await;
    assert_eq!(read.unwrap(), "Recibido");
    assert_eq!(n, 0);
    let (review, n, j) = l.run(Job::ReviewGit { test: false }, false).await;
    assert!(review.unwrap().ends_with("Recibido"));
    assert_eq!(n, 0);
    assert!(
        !serde_json::to_string(&j)
            .unwrap()
            .contains("REFERENCIA_FINAL")
    );
}
