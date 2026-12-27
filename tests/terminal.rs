#![cfg(target_os = "linux")]
//! Run the real interactive binary inside a Linux pseudo-terminal.
use neocat_rs::store::unique;
use rustix::{
    fs::{OFlags, fcntl_getfl, fcntl_setfl},
    pty::{self, OpenptFlags},
    termios::{Winsize, tcsetwinsize},
};
use std::{
    fs::{self, File},
    io::{ErrorKind, Read, Write},
    path::PathBuf,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};

struct Session {
    child: Child,
    master: File,
    buf: String,
    dir: PathBuf,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = fs::remove_dir_all(&self.dir);
    }
}
fn resize(master: &File, cols: u16, rows: u16) {
    tcsetwinsize(
        master,
        Winsize {
            ws_row: rows,
            ws_col: cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        },
    )
    .unwrap();
}
impl Session {
    fn new(args: &[&str]) -> Self {
        Self::with(args, |_, _| {})
    }
    fn with(args: &[&str], prepare: impl FnOnce(&std::path::Path, &mut Command)) -> Self {
        let dir = std::env::temp_dir().join(format!("interfaz-{}", unique()));
        fs::create_dir_all(dir.join("proyecto")).unwrap();
        let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
        let master: File = pty::openpt(flags).unwrap().into();
        pty::grantpt(&master).unwrap();
        pty::unlockpt(&master).unwrap();
        let slave: File = pty::ioctl_tiocgptpeer(&master, flags).unwrap().into();
        fcntl_setfl(&master, fcntl_getfl(&master).unwrap() | OFlags::NONBLOCK).unwrap();
        resize(&master, 110, 30);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_neo"));
        cmd.args(args)
            .current_dir(dir.join("proyecto"))
            .env("NEO_HOME", dir.join("config"))
            .env("COLORTERM", "truecolor")
            .env("TERM", "xterm-256color")
            .env_remove("NO_COLOR")
            .stdin(slave.try_clone().unwrap())
            .stdout(slave.try_clone().unwrap())
            .stderr(slave);
        prepare(&dir, &mut cmd);
        let child = cmd.spawn().unwrap();
        Self {
            child,
            master,
            dir,
            buf: String::new(),
        }
    }
    fn send(&mut self, keys: &str) {
        self.buf.clear();
        self.master.write_all(keys.as_bytes()).unwrap();
    }
    fn drain(&mut self) {
        let mut buf = [0u8; 65536];
        loop {
            match self.master.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => self.buf.push_str(&String::from_utf8_lossy(&buf[..n])),
                Err(e) if e.kind() == ErrorKind::WouldBlock || e.raw_os_error() == Some(5) => break,
                Err(e) => panic!("{e}"),
            }
        }
    }
    fn see(&mut self, expected: &str) {
        self.see_for(expected, 6)
    }
    fn see_for(&mut self, expected: &str, seconds: u64) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(seconds) {
            self.drain();
            if self.buf.contains(expected) {
                return;
            }
            if self.child.try_wait().unwrap().is_some() {
                self.drain();
                if self.buf.contains(expected) {
                    return;
                }
                break;
            }
            thread::sleep(Duration::from_millis(15));
        }
        let tail = self
            .buf
            .floor_char_boundary(self.buf.len().saturating_sub(1000));
        panic!("Falta {expected} · {:?}", &self.buf[tail..]);
    }
    fn exit(&mut self) {
        self.send("\x04");
        self.see("\x1b[?1049l");
        assert!(self.child.wait().unwrap().success());
    }
    fn journal(&self) -> neocat_rs::store::Journal {
        let project = fs::read_dir(self.dir.join("config/datos/proyectos"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        serde_json::from_slice(&fs::read(project.join("diario.json")).unwrap()).unwrap()
    }
}

#[test]
fn ensayo_pide_confirmacion_ignora_pegado_y_restaura_la_terminal() {
    let mut s = Session::new(&["demo", "--sin-animacion"]);
    s.see("Practica con Neo");
    s.send("Prueba uno\r");
    s.see("Autorizar una vez");
    s.send("\x1b[200~\x19sí\r\x1b[201~\r");
    thread::sleep(Duration::from_millis(200));
    s.drain();
    assert!(!s.buf.contains("Verificando") && !s.buf.contains("Ensayo completado"));
    s.send("\x19");
    s.see("Ensayo completado");
    s.exit();
    assert!(!s.dir.join("config").exists());
    assert_eq!(fs::read_dir(s.dir.join("proyecto")).unwrap().count(), 0);
}

#[test]
fn raton_modelos_teclado_y_cambio_de_tamano() {
    let mut s = Session::new(&["--sin-animacion"]);
    s.see("Hola, soy Neo.");
    s.send("\x1b[<0;33;13M");
    s.see("Prrrr");
    s.send("\x1bOQ");
    s.see("Elegir modelo");
    s.send("\x1b[B\x1b[B\r");
    s.see("GGUF local");
    resize(&s.master, 38, 18);
    s.send("\x1bOP");
    s.see("Atajos y comandos");
    s.send("\r");
    s.see("Escribe tu tarea");
    s.send("\x1b[200~/recordar Voy a usar Rust\x1b[201~\r");
    s.see("Lo recordaré");
    s.send("/memoria\r");
    s.see("Voy a usar Rust");
    s.send("\r");
    s.see("Lo recordaré");
    s.exit();
}
#[cfg(feature = "voz")]
#[test]
#[ignore = "Usa Whisper y el audio es-mx.wav de NEO_PRUEBA_WAV en lugar de un dispositivo"]
fn dictado_desde_f9_y_retirada_desde_shift_f9() {
    use std::os::unix::fs::PermissionsExt;
    let mut s = Session::with(&["--sin-animacion"], |dir, cmd| {
        let wav = std::env::var("NEO_PRUEBA_WAV").unwrap();
        let mut input = hound::WavReader::open(wav).unwrap();
        let pcm = input
            .samples::<i16>()
            .flat_map(|s| s.unwrap().to_le_bytes())
            .collect::<Vec<_>>();
        fs::write(dir.join("ffmpeg.pcm"), pcm).unwrap();
        let stub = dir.join("ffmpeg");
        fs::write(
            &stub,
            r#"#!/bin/sh
set -eu
cat "$0.pcm"
touch "$0.ok"
sleep 10
"#,
        )
        .unwrap();
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o700)).unwrap();
        cmd.env(
            "PATH",
            std::env::join_paths([dir, std::path::Path::new("/usr/bin")]).unwrap(),
        );
        fs::create_dir(dir.join("config")).unwrap();
        fs::write(dir.join("config/neo.toml"), "[voz]\nparciales=false\n").unwrap();
    });
    s.see("Hola, soy Neo.");
    s.send("\x1b[20~");
    s.see("Te escucho");
    let start = Instant::now();
    while !s.dir.join("ffmpeg.ok").exists() {
        assert!(start.elapsed() < Duration::from_secs(3));
        s.drain();
        thread::sleep(Duration::from_millis(20));
    }
    s.send("\x1b[20~");
    s.see("Transcribiendo");
    s.see_for("Revisa el texto", 180);
    s.see("distancia");
    s.send("\x1b[20;2~");
    s.see("Retiré el dictado");
    s.exit();
    assert!(s.journal().history.is_empty());
}

#[test]
fn permiso_por_linea_de_comandos_ignora_pegado_y_permite_rechazo() {
    let mut s = Session::new(&["gentleman", "--doctor"]);
    s.see("Ctrl+Y autoriza");
    s.send("\x1b[200~\x19\r\x1b[201~\r");
    thread::sleep(Duration::from_millis(200));
    assert!(s.child.try_wait().unwrap().is_none());
    s.send("n");
    s.see("Acción rechazada");
    assert!(!s.child.wait().unwrap().success());
}
#[test]
#[ignore = "Requiere llama-completion y los pesos de Qwen3.6 en las rutas predeterminadas"]
fn qwen_propone_edita_y_deshace_en_la_terminal_real() {
    let mut s = Session::with(&["--modelo", "gguf", "--sin-animacion"], |dir, _| {
        fs::write(dir.join("proyecto/saludo.txt"), "Buenas noches, Sol.\n").unwrap();
    });
    cambio_con_qwen(
        &mut s,
        "Usa leer para consultar saludo.txt. Después usa editar para cambiar únicamente Sol por Luna en ese archivo. No ejecutes comandos. Al guardar responde solo Listo.",
    );
}

#[test]
#[ignore = "Requiere llama-completion y los pesos de Qwen3.6 para probar el plan automático"]
fn qwen_planifica_edita_y_conserva_dos_tareas_pendientes() {
    let mut s = Session::with(&["--modelo", "gguf", "--sin-animacion"], |dir, _| {
        fs::write(dir.join("proyecto/saludo.txt"), "Buenas noches, Sol.\n").unwrap();
        fs::create_dir(dir.join("config")).unwrap();
        fs::write(
            dir.join("config/neo.toml"),
            r#"permisos="archivos"
[modelo]
pensar=false
max_tokens=1200
[gentleman]
automatico=true
engram=false
[web]
modo="apagado"
"#,
        )
        .unwrap();
    });
    let prompt = "Usa leer para consultar saludo.txt. Antes de editar, usa planificar con dos tareas de la forma Tarea | Comprobación para poder retomar el trabajo mañana. Luego usa editar para cambiar solo Sol por Luna en ese archivo. No ejecutes comandos. Al guardar responde solo Listo.";
    cambio_con_qwen(&mut s, prompt);
    let j = s.journal();
    assert!(j.changes.is_empty());
    let plan = j.feature.unwrap();
    assert_eq!(plan.goal, prompt);
    assert_eq!(plan.tasks.len(), 2);
    assert!(plan.evidence.is_empty() && plan.tasks.iter().all(|t| t.proof.is_none()));
    let report = j.notebook.report();
    assert!(
        report.contains("Guardé saludo.txt") && report.contains("Deshice el cambio en saludo.txt")
    );
}

fn cambio_con_qwen(s: &mut Session, prompt: &str) {
    let file = s.dir.join("proyecto/saludo.txt");
    s.see("Hola, soy Neo.");
    s.send(&format!("\x1b[200~{prompt}\x1b[201~\r"));
    s.see_for("¿Guardo este cambio?", 600);
    s.see("Editar saludo.txt");
    s.see("-Buenas noches, Sol.");
    s.see("+Buenas noches, Luna.");
    assert_eq!(fs::read_to_string(&file).unwrap(), "Buenas noches, Sol.\n");
    s.send("\x19");
    s.see_for("Turno terminado", 420);
    assert_eq!(fs::read_to_string(&file).unwrap(), "Buenas noches, Luna.\n");
    s.send("/deshacer\r");
    s.see("¿Deshago este cambio?");
    s.see("+Buenas noches, Sol.");
    s.send("\x19");
    s.see("Deshice el último cambio");
    assert_eq!(fs::read_to_string(&file).unwrap(), "Buenas noches, Sol.\n");
    s.exit();
}
#[test]
fn nvidia_muestra_la_consulta_antes_de_abrir_el_archivo_o_la_red() {
    let mut s = Session::with(&["--modelo", "nvidia", "--sin-animacion"], |dir, cmd| {
        let folder = dir.join(".config/nvidia");
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("agent.env"),
            "ANTHROPIC_AUTH_TOKEN=$(echo NUNCA_IMPRIMIR)",
        )
        .unwrap();
        cmd.env("HOME", dir)
            .env_remove("NEO_NVIDIA_TOKEN")
            .env_remove("NEOCAT_NVIDIA_TOKEN");
    });
    s.see("Hola, soy Neo.");
    s.send("\x1b[200~Consulta de prueba con naranja\x1b[201~\r");
    s.see("¿Envío tu consulta a NVIDIA?");
    s.see("agent.env");
    s.see("Consulta de prueba con naranja");
    assert!(!s.buf.contains("NUNCA_IMPRIMIR"));
    s.send("n");
    s.see("Acción rechazada");
    s.see("No ejecuté esa propuesta.");
    s.exit();
}

#[test]
fn un_comando_muestra_el_programa_y_conserva_los_argumentos() {
    let mut s = Session::new(&["ejecutar", "--", "printf", "%s", "$HOME; echo hola"]);
    s.see("Ctrl+Y autoriza");
    s.see("Programa · /");
    s.see("Carpeta · /");
    s.send("\x19");
    s.see("Salida · 0");
    s.see("$HOME; echo hola");
    assert!(s.child.wait().unwrap().success());
}

#[test]
fn la_instalacion_pendiente_solo_se_reanuda_en_la_sesion_local_autorizada() {
    use std::os::unix::fs::PermissionsExt;
    for (args, expected, offline) in [
        (vec!["--sin-animacion"], "Hola, soy Neo.", false),
        (vec!["demo"], "Practica con Neo", false),
        (vec!["--modelo", "nvidia"], "Hola, soy Neo.", false),
        (vec!["--sin-animacion"], "Hola, soy Neo.", true),
    ] {
        let should_retry = !offline && args == ["--sin-animacion"];
        let mut s = Session::with(&args, |dir, command| {
            let curl = dir.join("curl");
            fs::write(&curl, "#!/bin/sh\necho intento >> \"$0.visitas\"\nexit 6\n").unwrap();
            fs::set_permissions(&curl, fs::Permissions::from_mode(0o700)).unwrap();
            // Only the stub can be found. These tests must never use the network.
            command.env("PATH", dir);
            let run = |params: &[&str]| {
                Command::new(env!("CARGO_BIN_EXE_neo"))
                    .args(params)
                    .env("NEO_HOME", dir.join("config"))
                    .env("PATH", dir)
                    .current_dir(dir.join("proyecto"))
                    .output()
                    .unwrap()
            };
            let setup = run(&["instalar", "--automatico", "--aplicar"]);
            assert!(!setup.status.success());
            assert!(String::from_utf8_lossy(&setup.stderr).contains("reintentará"));
            if offline {
                assert!(run(&["automatico", "local"]).status.success());
            }
            assert!(run(&["automatico"]).status.success());
            assert!(
                dir.join("config/datos/herramientas/reintentar-automatico")
                    .exists()
            );
            assert_eq!(
                fs::read_to_string(dir.join("curl.visitas"))
                    .unwrap()
                    .lines()
                    .count(),
                3
            );
        });
        s.see(expected);
        assert_eq!(s.buf.contains("Reintento la instalación"), should_retry);
        s.exit();
        assert_eq!(
            s.dir
                .join("config/datos/herramientas/reintentar-automatico")
                .exists(),
            !should_retry
        );
        let attempts = fs::read_to_string(s.dir.join("curl.visitas")).unwrap();
        assert_eq!(attempts.lines().count(), if should_retry { 6 } else { 3 });
    }
}

#[test]
fn el_pegado_no_activa_el_perfil_automatico() {
    let mut s = Session::new(&["--sin-animacion"]);
    s.see("Hola, soy Neo.");
    s.send("\x1b[200~/automatico activar\x1b[201~\r");
    s.see("Autorizar una vez");
    s.send("\x1b[200~\x19\x1b[201~\r");
    s.send("n");
    s.see("No ejecuté esa propuesta.");
    s.send("/automatico\r");
    s.see("Web · pregunta");
    s.send("\r");
    s.see("Escribe una tarea");
    s.send("/automatico activar\r");
    s.see("Autorizar una vez");
    s.send("\x19");
    s.see("Web · auto");
    s.exit();
}
