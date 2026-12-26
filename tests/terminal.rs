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
        let dir = std::env::temp_dir().join(format!("interfaz-{}", unique()));
        fs::create_dir_all(dir.join("proyecto")).unwrap();
        let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
        let master: File = pty::openpt(flags).unwrap().into();
        pty::grantpt(&master).unwrap();
        pty::unlockpt(&master).unwrap();
        let slave: File = pty::ioctl_tiocgptpeer(&master, flags).unwrap().into();
        fcntl_setfl(&master, fcntl_getfl(&master).unwrap() | OFlags::NONBLOCK).unwrap();
        resize(&master, 110, 30);
        let child = Command::new(env!("CARGO_BIN_EXE_neo"))
            .args(args)
            .current_dir(dir.join("proyecto"))
            .env("NEO_HOME", dir.join("config"))
            .env("COLORTERM", "truecolor")
            .env("TERM", "xterm-256color")
            .env_remove("NO_COLOR")
            .stdin(slave.try_clone().unwrap())
            .stdout(slave.try_clone().unwrap())
            .stderr(slave)
            .spawn()
            .unwrap();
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
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(6) {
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
