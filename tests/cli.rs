use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
    sync::atomic::{AtomicU32, Ordering},
};
static ID: AtomicU32 = AtomicU32::new(0);

struct Lab(PathBuf);
impl Lab {
    fn new() -> Self {
        let root = std::env::temp_dir().join(format!(
            "neo-test-{}-{}",
            std::process::id(),
            ID.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        for name in ["uno", "dos", "home"] {
            fs::create_dir(root.join(name)).unwrap();
        }
        Self(root)
    }
    fn cmd(&self, dir: &str) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_neo"));
        c.current_dir(self.0.join(dir))
            .env("NEO_HOME", self.0.join("home"))
            .env("NO_COLOR", "1")
            .env_remove("NEO_NVIDIA_TOKEN");
        c
    }
    fn ok(&self, dir: &str, args: &[&str]) -> String {
        let out = self.cmd(dir).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?} {out:?}");
        stdout(&out)
    }
}
impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).unwrap()
}

#[test]
fn instalar_es_optativo_y_no_pisa_ediciones() {
    let l = Lab::new();
    let path = l.0.join("home/neo.toml");
    l.ok("uno", &["instalar"]);
    assert!(!path.exists());
    l.ok("uno", &["instalar", "--aplicar"]);
    assert!(path.is_file());
    fs::write(&path, "[ui]\nreduced_motion = true\n").unwrap();
    l.ok("dos", &["instalar", "--aplicar"]);
    assert_eq!(
        fs::read_to_string(path).unwrap(),
        "[ui]\nreduced_motion = true\n"
    );
}

#[test]
fn memoria_y_plan_por_carpeta() {
    let l = Lab::new();
    l.ok("uno", &["recordar", "El usuario prefiere español"]);
    l.ok("uno", &["plan", "Validar el formato de la fecha"]);
    assert!(l.ok("uno", &["memoria"]).contains("español"));
    assert!(!l.ok("dos", &["memoria"]).contains("español"));
    assert!(l.ok("uno", &["plan"]).contains("fecha"));
    assert!(!l.ok("dos", &["plan"]).contains("fecha"));
}

#[test]
fn estado_es_json_sin_transcripcion() {
    let l = Lab::new();
    let s = l.ok("uno", &["estado", "--json"]);
    let status: serde_json::Value = serde_json::from_str(&s).unwrap();
    assert_eq!(status["activo"], false);
    assert_eq!(status["proyecto"], "uno");
    assert!(status.get("texto").is_none());
}
