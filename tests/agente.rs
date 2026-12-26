use neocat_rs::{
    agent::{Event, Job, Mode, Running},
    config::{Config, Mcp, Motor, Paths},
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
