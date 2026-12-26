use neocat_rs::workspace::{Proposal, Workspace};
use std::{fs, os::unix::fs::symlink, path::PathBuf};
struct Tmp(PathBuf);
impl Tmp {
    fn new() -> Self {
        let p = std::env::temp_dir().join(neocat_rs::store::unique());
        fs::create_dir(&p).unwrap();
        fs::write(p.join("a.rs"), "fn main() {\n    hola();\n}\n").unwrap();
        Self(p)
    }
    fn ws(&self) -> Workspace {
        Workspace::new(&self.0).unwrap()
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn solo_proyecto_sin_secretos_ni_enlaces() {
    let d = Tmp::new();
    let w = d.ws();
    for p in [
        ".env",
        ".env.dev",
        "id_ed25519",
        "privada.pem",
        "token.key",
        "credentials.json",
        "agent.env",
    ] {
        fs::write(d.0.join(p), "secreto").unwrap();
        assert!(w.read(p).is_err(), "{p}");
    }
    symlink("a.rs", d.0.join("link")).unwrap();
    symlink("/tmp", d.0.join("outside")).unwrap();
    for p in [
        "link",
        "outside/test",
        "../a",
        "/etc/hosts",
        ".git/config",
        "a\n.rs",
    ] {
        assert!(w.read(p).is_err(), "{p}");
    }
    assert!(!w.list(".").unwrap().contains(".env"));
    assert!(!w.search("secreto").unwrap().contains("secreto"));
    assert!(w.search("hola").unwrap().contains("a.rs:2"));
}
#[test]
fn solo_escribe_si_la_propuesta_sigue_vigente() {
    let d = Tmp::new();
    let w = d.ws();
    let p = w.edit("a.rs", "hola", "otra").unwrap();
    assert!(p.preview().contains("-    hola();") && p.preview().contains("+    otra();"));
    assert!(w.read("a.rs").unwrap().contains("hola"));
    fs::write(d.0.join("a.rs"), "nuevo").unwrap();
    assert!(w.apply(&p).is_err());
    assert_eq!(w.read("a.rs").unwrap(), "nuevo");
    let p = w.create("b.txt", "nuevo").unwrap();
    fs::write(d.0.join("b.txt"), "otro").unwrap();
    assert!(w.apply(&p).is_err());
    assert_eq!(w.read("b.txt").unwrap(), "otro");
}
#[test]
fn deshacer_es_otra_propuesta() {
    let d = Tmp::new();
    let w = d.ws();
    let p = w.edit("a.rs", "hola", "prueba").unwrap();
    let c = w.apply(&p).unwrap();
    assert!(w.read("a.rs").unwrap().contains("prueba"));
    w.apply(&Proposal::undo(&c)).unwrap();
    assert!(w.read("a.rs").unwrap().contains("hola"));
    let n = w.create("b.txt", "nuevo").unwrap();
    let c = w.apply(&n).unwrap();
    w.apply(&Proposal::undo(&c)).unwrap();
    assert!(!d.0.join("b.txt").exists());
}
#[test]
fn no_se_puede_desviar_una_escritura() {
    let d = Tmp::new();
    let w = d.ws();
    fs::create_dir(d.0.join("src")).unwrap();
    let p = w.create("src/test", "nuevo").unwrap();
    fs::rename(d.0.join("src"), d.0.join("otro")).unwrap();
    symlink("otro", d.0.join("src")).unwrap();
    assert!(w.apply(&p).is_err());
    assert!(!d.0.join("otro/test").exists());
}
