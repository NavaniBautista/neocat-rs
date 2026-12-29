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
    // A deterministic model makes proposals. The actual terminal, worker,
    // file operations, commands and journal still belong to the real binary.
    fn scripted(steps: &str) -> Self {
        Self::scripted_with(steps, |_| {})
    }
    fn scripted_with(steps: &str, configure: impl FnOnce(&mut neocat_rs::config::Config)) -> Self {
        use std::os::unix::fs::PermissionsExt;
        Self::with(&["--modelo", "gguf", "--sin-animacion"], |dir, _| {
            let program = dir.join("modelo");
            let script = format!(
                r#"#!/bin/sh
set -eu
step=0
if [ -f "$0.step" ]; then read -r step < "$0.step"; fi
step=$((step + 1))
echo "$step" > "$0.step"
case "$step" in
{steps}
*) echo 'Fin del recorrido' ;;
esac
"#
            );
            fs::write(&program, script).unwrap();
            fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).unwrap();
            let mut cfg = neocat_rs::config::Config::default();
            cfg.modelo.binario = program;
            cfg.modelo.pesos = dir.join("modelo.gguf");
            fs::write(&cfg.modelo.pesos, "").unwrap();
            cfg.web.modo = neocat_rs::config::Internet::Apagado;
            configure(&mut cfg);
            fs::create_dir(dir.join("config")).unwrap();
            fs::write(dir.join("config/neo.toml"), toml::to_string(&cfg).unwrap()).unwrap();
        })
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
    fn enable_auto(&mut self) {
        self.send("\x1b[19~");
        self.see("Automático para esta sesión");
        self.send("\x19");
        self.see("F8 Auto activo");
    }
    fn reject_proposal(&mut self) {
        self.send("n");
        // Closing the overlay repaints earlier rejections while the worker
        // is still finishing. Wait for this turn's idle state before typing.
        self.see("Neo · Aquí estoy · proyecto");
        self.see("No ejecuté esa propuesta.");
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
fn inicio_automatico_edita_y_pregunta_antes_de_comandos_y_configuracion() {
    let mut s = Session::scripted_with(
        r#"
1) echo '{"herramienta":"crear","argumentos":{"ruta":"nota.txt","contenido":"Sol"}}' ;;
2) echo '{"herramienta":"editar","argumentos":{"ruta":"nota.txt","original":"Sol","nuevo":"Luna"}}' ;;
3) echo '{"herramienta":"ejecutar","argumentos":{"argv":["touch","prueba"]}}' ;;
4) echo '{"herramienta":"crear","argumentos":{"ruta":"AGENTS.md","contenido":"Datos"}}' ;;
5) echo '{"herramienta":"crear","argumentos":{"ruta":"segunda.txt","contenido":"Sol"}}' ;;
"#,
        |c| {
            c.gentleman.automatico = true;
            c.ui.auto_ediciones = true;
            c.modelo.contexto = 131072;
            c.modelo.max_tokens = 32768;
            c.modelo.limite_pasos = 32;
        },
    );
    s.see("F8 Auto editar");
    s.see("128K");
    s.send("/contexto\r");
    s.see("131072 tokens");
    s.see("32768 tokens");
    s.send("\x1b");
    s.see("F8 Auto editar");
    s.send("/capacidades\r");
    s.see("Crear y editar");
    s.send("\x1b");
    s.see("F8 Auto editar");
    s.send("Edita la nota y prueba el cambio\r");
    s.see("Autorizar una vez");
    s.see("touch prueba");
    let project = s.dir.join("proyecto");
    assert_eq!(
        fs::read_to_string(project.join("nota.txt")).unwrap(),
        "Luna"
    );
    assert!(!project.join("prueba").exists());
    s.send("\x1b[19~");
    s.see("Activar y aceptar");
    s.send("\x1b");
    s.see("Autorizar una vez");
    s.reject_proposal();
    assert!(!project.join("prueba").exists());
    s.send("Actualiza las instrucciones\r");
    s.see("Crear AGENTS.md");
    s.see("Autorizar una vez");
    s.reject_proposal();
    assert!(!project.join("AGENTS.md").exists());
    s.send("\x1b[19~");
    s.see("F8 Automático");
    s.send("Otra nota\r");
    s.see("Crear segunda.txt");
    s.see("Autorizar una vez");
    assert!(!project.join("segunda.txt").exists());
    s.reject_proposal();
    s.exit();
}

#[test]
fn f8_desde_una_propuesta_cubre_ediciones_y_comandos_hasta_apagarlo() {
    let mut s = Session::scripted(
        r#"
1) echo '{"herramienta":"crear","argumentos":{"ruta":"nota.txt","contenido":"Sol"}}' ;;
2) echo '{"herramienta":"editar","argumentos":{"ruta":"nota.txt","original":"Sol","nuevo":"Luna"}}' ;;
3) echo '{"herramienta":"ejecutar","argumentos":{"argv":["touch","prueba"]}}' ;;
4) echo '{"herramienta":"ejecutar","argumentos":{"argv":["cat","nota.txt"]}}' ;;
"#,
    );
    let file = s.dir.join("proyecto/nota.txt");
    s.see("Hola, soy Neo.");
    s.send("Cambia la nota y comprueba el resultado\r");
    s.see("¿Guardo este cambio?");
    s.see("F8 Automático");
    s.send("\x1b[19~");
    s.see("También aceptaré la propuesta");
    s.send("\x1b[200~\x19sí\r\x1b[201~\rn");
    s.see("Autorizar una vez");
    assert!(!file.exists());
    s.enable_auto();
    s.see("Fin del recorrido");
    for preview in [
        "Crear nota.txt",
        "Editar nota.txt",
        "$ touch prueba",
        "$ cat nota.txt",
    ] {
        s.see(preview);
    }
    assert!(!s.buf.contains("Autorizar una vez"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "Luna");
    assert!(s.dir.join("proyecto/prueba").is_file());
    let j = s.journal();
    assert_eq!(j.changes.len(), 2);
    assert_eq!(
        j.history[0]
            .activity
            .iter()
            .filter(|s| s.contains("salida 0"))
            .count(),
        2
    );
    s.send("/deshacer\r");
    s.see("Deshice el último cambio");
    assert_eq!(fs::read_to_string(&file).unwrap(), "Sol");
    s.send("\x1b[19~");
    s.see("F8 Automático");
    s.send("/deshacer\r");
    s.see("¿Deshago este cambio?");
    s.send("n");
    s.see("No ejecuté esa propuesta.");
    assert!(file.exists());
    s.exit();
}

#[test]
fn f8_a_mitad_del_turno_devuelve_la_siguiente_propuesta_a_modo_manual() {
    let mut s = Session::scripted(
        r#"
1) echo '{"herramienta":"crear","argumentos":{"ruta":"uno","contenido":"listo"}}' ;;
2) for i in $(seq 1 400); do [ ! -f "$0.continuar" ] || break; sleep 0.02; done
   [ -f "$0.continuar" ] || exit 1
   echo '{"herramienta":"ejecutar","argumentos":{"argv":["touch","dos"]}}' ;;
"#,
    );
    s.see("Hola, soy Neo.");
    s.enable_auto();
    s.send("Haz las dos acciones\r");
    s.see("Guardado · uno");
    s.send("\x1b[19~");
    s.see("Esc  Detener");
    fs::write(s.dir.join("modelo.continuar"), "").unwrap();
    s.see("¿Ejecuto este comando una vez?");
    s.see("$ touch dos");
    s.send("n");
    s.see("No ejecuté esa propuesta.");
    assert!(s.dir.join("proyecto/uno").exists());
    assert!(!s.dir.join("proyecto/dos").exists());
    s.exit();
}

#[test]
fn auto_por_comando_exige_confirmacion_y_no_acepta_preferencias() {
    let mut s = Session::new(&["--sin-animacion"]);
    s.see("Hola, soy Neo.");
    s.send("/auto\r");
    s.see("Automático para esta sesión");
    s.send("\x1b[200~\x19\x1b[201~\r");
    s.send("\x19");
    s.see("F8 Auto activo");
    s.send("/internet permitir ejemplo.org\r");
    s.see("¿Guardo esta preferencia para la carpeta?");
    assert!(!s.buf.contains("F8 Automático"));
    s.send("n");
    s.see("No ejecuté esa propuesta.");
    assert!(s.journal().dominios.is_empty());
    s.send("/automatico local\r");
    s.see("Autorizar una vez");
    s.send("\x19");
    s.see("Web · apagada");
    s.see("F8 Automático");
    s.exit();
}

#[test]
fn auto_con_raton_respeta_los_dominios_y_usa_engram_hasta_cambiar_de_sesion() {
    use std::os::unix::fs::PermissionsExt;
    let mut s = Session::with(&["--sin-animacion"], |dir, _| {
        let stub = |name: &str, script: &str| {
            let path = dir.join(name);
            fs::write(&path, format!("#!/bin/sh\nset -eu\n{script}")).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
            path
        };
        let mut cfg = neocat_rs::config::Config::default();
        cfg.gentleman.engram = true;
        cfg.gentleman.bin_engram = stub(
            "engram",
            r#"
            [ "$1" = save ] && [ "$4" = --project ] || exit 1
            echo "$3" > nota
        "#,
        );
        cfg.web.bin_curl = stub(
            "curl",
            r#"
            for url; do :; done
            echo "$url" >> visitas
            printf 'Página de prueba\n200\ntext/plain'
        "#,
        );
        fs::create_dir(dir.join("config")).unwrap();
        fs::write(dir.join("config/neo.toml"), toml::to_string(&cfg).unwrap()).unwrap();
    });
    s.see("Hola, soy Neo.");
    s.send("\x1b[<0;19;29M");
    s.see("Automático para esta sesión");
    s.see("guardar notas y planes en Engram");
    s.send("\x1b[<0;51;28M");
    s.see("F8 Auto activo");
    s.send("/web https://docs.rs/serde/\r");
    s.see("GET https://docs.rs/serde/");
    s.see("Página de prueba");
    s.send("/web https://ejemplo.org/\r");
    s.see("fuera de la lista");
    s.send("/guardar Usamos Rust\r");
    s.see("Recuerdo guardado en Engram");
    s.send("/nueva\r");
    s.see("F8 Automático");
    s.send("/guardar Otro dato\r");
    s.see("¿Guardo esta nota en Engram?");
    s.send("n");
    s.see("No ejecuté esa propuesta.");
    s.exit();
    let project = s.dir.join("proyecto");
    assert_eq!(
        fs::read_to_string(project.join("visitas")).unwrap(),
        "https://docs.rs/serde/\n"
    );
    assert_eq!(
        fs::read_to_string(project.join("nota")).unwrap(),
        "Usamos Rust\n"
    );
}

#[test]
fn esc_detiene_el_turno_automatico_y_desactiva_el_permiso() {
    let mut s = Session::scripted(
        r#"
1) echo '{"herramienta":"ejecutar","argumentos":{"argv":["sleep","30"]}}' ;;
2) echo '{"herramienta":"crear","argumentos":{"ruta":"pendiente","contenido":"no"}}' ;;
"#,
    );
    s.see("Hola, soy Neo.");
    s.enable_auto();
    s.send("Espera y crea el archivo\r");
    s.see("Ejecutando el comando autorizado");
    s.send("\x1b");
    s.see("Turno interrumpido");
    s.see("F8 Automático");
    assert!(!s.dir.join("proyecto/pendiente").exists());
    assert!(s.journal().history.is_empty());
    s.exit();
}

#[test]
#[ignore = "Requiere llama-completion y los pesos locales de Qwen3.6"]
fn qwen_edita_y_deshace_con_un_solo_permiso_de_sesion() {
    let mut s = Session::with(&["--modelo", "gguf", "--sin-animacion"], |dir, _| {
        fs::write(dir.join("proyecto/saludo.txt"), "Buenas noches, Sol.\n").unwrap();
        fs::create_dir(dir.join("config")).unwrap();
        fs::write(
            dir.join("config/neo.toml"),
            "permisos='archivos'\n[web]\nmodo='apagado'\n",
        )
        .unwrap();
    });
    let file = s.dir.join("proyecto/saludo.txt");
    s.see("Hola, soy Neo.");
    s.enable_auto();
    s.send("\x1b[200~Usa leer para consultar saludo.txt. Después usa editar para cambiar únicamente Sol por Luna en ese archivo. Al guardar responde solo Listo.\x1b[201~\r");
    s.see_for("Turno terminado", 900);
    s.see("Editar saludo.txt");
    assert!(!s.buf.contains("Autorizar una vez"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "Buenas noches, Luna.\n");
    s.send("/deshacer\r");
    s.see("Deshice el último cambio");
    assert!(!s.buf.contains("Autorizar una vez"));
    assert_eq!(fs::read_to_string(&file).unwrap(), "Buenas noches, Sol.\n");
    s.exit();
    assert!(s.journal().changes.is_empty());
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
fn web_directa_en_pausa_y_nvidia_no_muestra_permisos_ni_inicia_un_turno_de_modelo() {
    use std::os::unix::fs::PermissionsExt;
    let mut s = Session::with(&["--sin-animacion"], |dir, cmd| {
        let reader = dir.join("lector");
        fs::write(
            &reader,
            r#"#!/bin/sh
set -eu
for url; do :; done
echo "$url" >> visitas
printf 'WEB_OK_%s\n200\ntext/plain' "$(wc -l < visitas)"
"#,
        )
        .unwrap();
        fs::set_permissions(&reader, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir(dir.join("config")).unwrap();
        fs::write(
            dir.join("config/neo.toml"),
            format!(
                "[modelo]\nmodo_local='pausa'\n[web]\nmodo='directo'\nbin_curl='{}'\n",
                reader.display()
            ),
        )
        .unwrap();
        cmd.env("NEO_NVIDIA_TOKEN", "solo-prueba").env("HOME", dir);
    });
    s.see("Qwen 3.6 · en pausa");
    s.see("Web directa");
    for (input, result) in [
        ("Busca en internet Rust", "WEB_OK_1"),
        ("/consulta Busca Tokio en internet", "WEB_OK_2"),
        ("/web https://docs.rs/", "WEB_OK_3"),
    ] {
        s.send(&format!("{input}\r"));
        s.see(result);
        assert!(!s.buf.contains("¿Consulto") && !s.buf.contains("Autorizar una vez"));
    }
    s.send("\x1bOQ");
    s.see("GGUF en pausa");
    s.send("\x1b[A\r");
    s.see("NVIDIA · nube");
    s.send("Busca en inernet Neo\r");
    s.see("WEB_OK_4");
    assert!(!s.buf.contains("¿Envío") && !s.buf.contains("¿Consulto"));
    assert!(s.journal().history.is_empty());
    s.send("Pregunta para el modelo\r");
    // The terminal can repaint the previous search while the worker starts.
    // Inspect the complete consent preview, not the earlier transcript.
    let title = "¿Envío tu consulta a NVIDIA?";
    s.see(title);
    s.see("Autorizar una vez");
    let (_, preview) = s.buf.split_once(title).unwrap();
    assert!(preview.contains("Pregunta para el modelo"));
    assert!(!preview.contains("WEB_OK_") && !preview.contains("Busca en inernet Neo"));
    s.send("n");
    s.see("No ejecuté esa propuesta.");
    assert!(s.journal().history.is_empty());
    assert_eq!(
        fs::read_to_string(s.dir.join("proyecto/visitas")).unwrap(),
        "https://lite.duckduckgo.com/lite/?q=Rust\nhttps://lite.duckduckgo.com/lite/?q=Tokio\nhttps://docs.rs/\nhttps://lite.duckduckgo.com/lite/?q=Neo\n"
    );
    s.exit();
}

#[test]
fn web_directa_se_autoriza_solo_al_cambiar_la_preferencia_desde_el_chat() {
    use neocat_rs::config::Internet;
    let mut s = Session::new(&["--sin-animacion"]);
    s.see("Hola, soy Neo.");
    s.send("/internet directo\r");
    s.see("¿Guardo esta preferencia para la carpeta?");
    s.send("n");
    s.see("No ejecuté esa propuesta.");
    assert_eq!(s.journal().internet, None);
    s.send("/internet directo\r");
    s.see("¿Guardo esta preferencia para la carpeta?");
    s.send("\x19");
    s.see("Web · directa");
    assert_eq!(s.journal().internet, Some(Internet::Directo));
    s.send("/internet pregunta\r");
    s.see("Consultas de internet");
    s.see("Web · pregunta");
    assert_eq!(s.journal().internet, Some(Internet::Pregunta));
    s.send("\x1b");
    s.see("F8 Automático");
    s.exit();
}

#[test]
fn en_pausa_enter_conserva_el_borrador_y_cambiar_a_nvidia_no_lo_envia() {
    let mut s = Session::with(&["--sin-animacion"], |dir, cmd| {
        fs::create_dir(dir.join("config")).unwrap();
        fs::write(
            dir.join("config/neo.toml"),
            "[modelo]\nmodo_local='pausa'\n",
        )
        .unwrap();
        cmd.env("NEO_NVIDIA_TOKEN", "solo-prueba").env("HOME", dir);
    });
    s.see("Qwen 3.6 · en pausa");
    s.send("/consulta Saludo de prueba\r");
    s.see("Sin enviar");
    s.see("Conservé tu borrador");
    s.send("\x1b");
    s.see("/consulta Saludo de prueba");
    s.send("\x1bOQ");
    s.see("GGUF en pausa");
    s.send("\x1b[A\r");
    s.see("/consulta Saludo de prueba");
    assert!(!s.buf.contains("¿Envío") && s.journal().history.is_empty());
    s.send("\r");
    s.see("¿Envío tu consulta a NVIDIA?");
    s.see("Saludo de prueba");
    s.send("n");
    s.see("No ejecuté esa propuesta.");
    assert!(s.journal().history.is_empty());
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

#[test]
fn wsl_sin_wt_session_muestra_el_retrato_y_f3_sin_alterar_el_texto() {
    let mut s = Session::with(&["demo", "--sin-animacion"], |_, cmd| {
        for key in [
            "WT_SESSION",
            "WT_PROFILE_ID",
            "TERM_PROGRAM",
            "NEO_SIXEL",
            "TMUX",
            "STY",
            "SSH_TTY",
            "SSH_CONNECTION",
            "VTE_VERSION",
            "VSCODE_PID",
            "KONSOLE_VERSION",
            "KITTY_WINDOW_ID",
            "WEZTERM_PANE",
            "ALACRITTY_WINDOW_ID",
        ] {
            cmd.env_remove(key);
        }
        cmd.env("WSL_DISTRO_NAME", "Ubuntu");
    });
    let image = "\x1bP0;1q\"1;1;";
    s.see("\x1b[?2026l");
    assert!(s.buf.contains(&format!("{image}400;400")));
    assert!(s.buf.contains("\x1b\\"));
    s.send("Borrador");
    s.see("Borrador");
    assert!(!s.buf.contains(image));
    s.send("\x1bOR");
    s.see("\x1b[?2026l");
    assert!(s.buf.contains(&format!("{image}560;560")));
    assert!(s.buf.contains("Esc  Volver"));
    s.send("\x10");
    s.see("Prrrr");
    s.see("\x1b[?2026l");
    assert!(s.buf.contains(image));
    s.send("\x1b");
    s.see("Borrador");
    s.send("\x15");
    s.see("Escribe una tarea de prueba");
    s.exit();
    assert!(!s.dir.join("config").exists());
    assert_eq!(fs::read_dir(s.dir.join("proyecto")).unwrap().count(), 0);
}
