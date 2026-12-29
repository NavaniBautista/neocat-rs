use neocat_rs::workspace::{Proposal, Workspace};
#[cfg(unix)]
use std::os::unix::fs::symlink;
use std::{fs, path::PathBuf};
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
    #[cfg(unix)]
    {
        symlink("a.rs", d.0.join("link")).unwrap();
        symlink("/tmp", d.0.join("outside")).unwrap();
    }
    fs::hard_link(d.0.join("a.rs"), d.0.join("doble.rs")).unwrap();
    assert!(w.read("doble.rs").is_err());
    fs::remove_file(d.0.join("doble.rs")).unwrap();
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
fn las_lecturas_largas_indican_donde_continuar_y_si_falta_texto() {
    let d = Tmp::new();
    let w = d.ws();
    let path = d.0.join("lista.txt");
    let row = format!("{} FIN", "á".repeat(3500));
    fs::write(&path, format!("{row}\n{row}\nFinal\n")).unwrap();
    let first = w.lines("lista.txt", 1, 3).unwrap();
    assert!(first.contains(&format!("1 | {row}\n")) && first.ends_with("inicio=2"));
    assert_eq!(
        w.lines("lista.txt", 2, 2).unwrap(),
        format!("2 | {row}\n3 | Final\n")
    );
    fs::write(&path, "🐱".repeat(4000)).unwrap();
    let huge = w.lines("lista.txt", 1, 1).unwrap();
    assert!(huge.len() <= 12000 && huge.contains("línea recortada"));
    fs::write(&path, "a\n".repeat(401)).unwrap();
    assert!(
        w.lines("lista.txt", 1, 600)
            .unwrap()
            .ends_with("inicio=401")
    );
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
#[cfg(unix)]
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

#[test]
fn editar_y_deshacer_con_acentos_espacios_y_final_windows() {
    let d = Tmp::new();
    let w = d.ws();
    let name = "mi carpeta/versión ñ.txt";
    let created = w
        .apply(&w.create(name, "Sol\r\nLuna\r\n").unwrap())
        .unwrap();
    let edit = w.apply(&w.edit(name, "Sol", "Maíz").unwrap()).unwrap();
    assert_eq!(w.read(name).unwrap(), "Maíz\r\nLuna\r\n");
    assert!(w.search("Maíz").unwrap().contains("versión ñ.txt"));
    w.apply(&Proposal::undo(&edit)).unwrap();
    w.apply(&Proposal::undo(&created)).unwrap();
    assert!(!d.0.join(name).exists());
}

#[cfg(windows)]
#[test]
fn las_rutas_de_herramientas_no_admiten_unidades_uniones_ni_flujos() {
    let d = Tmp::new();
    let w = d.ws();
    for p in [
        r"C:\Windows\win.ini",
        r"..\a.rs",
        r"\\host\docs\nota",
        r"a.rs:privado",
        "NUL",
        "file.",
    ] {
        assert!(w.read(p).is_err() && w.create(p, "no").is_err());
    }
    let dir = d.0.join("src");
    fs::create_dir(&dir).unwrap();
    let proposal = w.create("src/prueba", "no").unwrap();
    fs::rename(&dir, d.0.join("actual")).unwrap();
    if std::os::windows::fs::symlink_dir(d.0.join("actual"), &dir).is_ok() {
        assert!(w.apply(&proposal).is_err());
        assert!(!d.0.join("actual/prueba").exists());
    }
}
