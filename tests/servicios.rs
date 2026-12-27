//! Live, explicitly selected tests. All inputs are synthetic and all state
//! goes in an isolated user profile, including the Engram database.
use neocat_rs::{
    config::Paths,
    store::{Project, unique},
};
use std::{fs, path::PathBuf, process::Command};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("neo-live-{}", unique()));
        for dir in ["perfil", "config", "appdata", "proyecto"] {
            fs::create_dir_all(path.join(dir)).unwrap();
        }
        Self(path)
    }
    fn run(&self, exe: impl AsRef<std::ffi::OsStr>, args: &[&str]) -> String {
        let profile = self.0.join("perfil");
        let out = Command::new(exe)
            .current_dir(self.0.join("proyecto"))
            .env("NEO_HOME", self.0.join("config"))
            .env("HOME", &profile)
            .env("USERPROFILE", &profile)
            .env("LOCALAPPDATA", self.0.join("appdata"))
            .env("APPDATA", self.0.join("appdata"))
            .env("XDG_CONFIG_HOME", profile.join(".config"))
            .env("XDG_DATA_HOME", profile.join(".local/share"))
            .env("XDG_STATE_HOME", profile.join(".local/state"))
            .env("ENGRAM_DATA_DIR", profile.join(".engram"))
            .env_remove("ENGRAM_PROJECT")
            .env_remove("ENGRAM_CLOUD_TOKEN")
            .env_remove("ENGRAM_CLOUD_URL")
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{args:?} · {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    }
    fn neo(&self, args: &[&str]) -> String {
        self.run(env!("CARGO_BIN_EXE_neo"), args)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
#[ignore = "Consulta el manual público de Rust por HTTPS"]
fn web_publica_con_curl_real() {
    let f = Fixture::new();
    f.neo(&["internet", "automatico"]);
    let text = f.neo(&["web", "https://doc.rust-lang.org/book/"]);
    assert!(
        text.contains("https://doc.rust-lang.org/book/")
            && text.contains("The Rust Programming Language"),
        "{}",
        neocat_rs::store::cut(&text, 300)
    );
}

#[test]
#[ignore = "Descarga herramientas oficiales verificadas y prueba Engram en un perfil temporal"]
fn paquetes_verificados_y_engram_real() {
    let f = Fixture::new();
    let install = f.neo(&["instalar", "--automatico", "--aplicar"]);
    assert!(install.contains("Instalado") && install.contains("engram"));
    let paths = Paths {
        config: f.0.join("config/neo.toml"),
        state: f.0.join("config/datos"),
    };
    let config = paths.load().unwrap();
    let p = Project::at(&paths, &f.0.join("proyecto")).unwrap();
    assert!(config.gentleman.bin_engram.is_absolute());
    assert!(config.gentleman.engram && config.gentleman.automatico);
    let key = &p.key;
    for message in ["color naranja", "color mandarina"] {
        f.run(
            &config.gentleman.bin_engram,
            &[
                "save",
                "Prueba de Neo",
                message,
                "--topic",
                "neo/actividad",
                "--type",
                "session_summary",
                "--project",
                key,
            ],
        );
    }
    let found = f.neo(&["engram", "--buscar", "mandarina"]);
    assert!(found.contains("mandarina"), "{found}");
    assert!(
        !f.neo(&["engram", "--buscar", "naranja"])
            .contains("color naranja")
    );
    let context = f.neo(&["engram"]);
    assert!(
        context.contains("Prueba de Neo") || context.contains("mandarina"),
        "{context}"
    );
    #[cfg(target_os = "linux")]
    {
        assert!(config.gentleman.bin_gentle.is_file());
        assert!(config.gentleman.bin_gga.is_file());
    }
}
