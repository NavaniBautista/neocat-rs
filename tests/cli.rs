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
        Self::under(&std::env::temp_dir())
    }
    fn under(base: &std::path::Path) -> Self {
        let root = base.join(format!(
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
fn al_reabrir_limpia_solo_consultas_interrumpidas_del_proyecto_libre() {
    use neocat_rs::{config::Paths, store::Project};

    let lab = Lab::new();
    let paths = Paths {
        config: lab.0.join("home/neo.toml"),
        state: lab.0.join("home/datos"),
    };
    let p = Project::at(&paths, &lab.0.join("uno")).unwrap();
    lab.ok("uno", &["recordar", "Nota anterior al reinicio"]);
    let diary = p.state.join("diario.json");
    let saved = fs::read(&diary).unwrap();
    let lease = p.lock().unwrap();
    let prompt = p.state.join(".consulta-12345-42-0");
    fs::write(&prompt, "Consulta de prueba").unwrap();
    let keep = [
        p.root.join(".consulta-12345-42-0"),
        p.state.join(".consulta-1-2-3.txt"),
        p.state.join(".consulta-1--3"),
        p.state.join(".consulta-1-2-3-4"),
        p.state.join(".guardando-1-2-3"),
    ];
    for path in &keep {
        fs::write(path, "Conservar").unwrap();
    }
    fs::create_dir(p.state.join(".consulta-1-2-3")).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(&diary, p.state.join(".consulta-1-2-4")).unwrap();
    let blocked = lab
        .cmd("uno")
        .args(["recordar", "Otra nota"])
        .output()
        .unwrap();
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("Ya estoy en esta carpeta"));
    assert!(prompt.is_file());
    drop(lease);

    lab.ok("dos", &["recordar", "Otro proyecto"]);
    assert!(prompt.is_file());
    let _lease = p.lock().unwrap();
    assert!(!prompt.exists());
    assert_eq!(fs::read(&diary).unwrap(), saved);
    assert!(p.state.join(".consulta-1-2-3").is_dir());
    #[cfg(unix)]
    assert!(p.state.join(".consulta-1-2-4").is_symlink());
    for path in keep {
        assert_eq!(fs::read_to_string(path).unwrap(), "Conservar");
    }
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
#[cfg(feature = "voz")]
#[test]
fn el_silencio_no_genera_texto() {
    let lab = Lab::new();
    let path = lab.0.join("silencio.wav");
    let mut output = hound::WavWriter::create(
        &path,
        hound::WavSpec {
            channels: 1,
            sample_rate: 16000,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        },
    )
    .unwrap();
    for _ in 0..16000 {
        output.write_sample(0i16).unwrap();
    }
    output.finalize().unwrap();
    let r = lab
        .cmd("uno")
        .args(["voz", "transcribir", path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(!r.status.success() && r.stdout.is_empty());
    assert!(String::from_utf8_lossy(&r.stderr).contains("silencio"));
}

#[cfg(feature = "voz")]
#[test]
#[ignore = "Necesita pesos de Whisper y NEO_PRUEBA_WAV con el ejemplo es-mx.wav de Azure-Samples"]
fn reconoce_espanol_de_mexico() {
    let lab = Lab::new();
    let path = std::env::var("NEO_PRUEBA_WAV").unwrap();
    let transcript = lab.ok("uno", &["voz", "transcribir", &path]);
    let words = transcript.to_lowercase().replace(['¿', '?', '.', ','], "");
    assert_eq!(
        words.trim(),
        "cuál es la distancia entre la tierra y la luna cuál es la montaña más alta de la tierra"
    );
}
#[test]
fn preferencias_locales_separadas_y_web_sin_permiso_en_tuberias() {
    let lab = Lab::new();
    assert!(lab.ok("uno", &["internet"]).contains("Web · pregunta"));
    lab.ok("uno", &["internet", "automatico"]);
    lab.ok("uno", &["pensar", "maximo"]);
    lab.ok("uno", &["voz", "modo", "cambiar"]);
    assert!(lab.ok("uno", &["internet"]).contains("Web · auto"));
    assert!(lab.ok("dos", &["internet"]).contains("Web · pregunta"));
    assert!(lab.ok("uno", &["pensar"]).contains("máximo"));
    assert!(lab.ok("dos", &["pensar"]).contains("bajo"));
    assert!(lab.ok("uno", &["voz", "modo"]).contains("mandar"));
    assert!(lab.ok("dos", &["voz", "modo"]).contains("esperar"));
    let r = lab
        .cmd("dos")
        .args(["web", "https://docs.rs/"])
        .output()
        .unwrap();
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("autorización"));
}
#[test]
fn dominios_por_carpeta_sin_activar_la_red_ni_alterar_otro_proyecto() {
    let lab = Lab::new();
    lab.ok("uno", &["internet", "apagado"]);
    for host in [
        "127.0.0.1",
        "localhost",
        "red.local",
        "host.internal",
        "https://docs.rs",
        "*.ejemplo.org",
        "ejemplo.org:8080",
        "localhost%2eorg",
        "uno.org dos.org",
    ] {
        let result = lab
            .cmd("uno")
            .args(["internet", "permitir", host])
            .output()
            .unwrap();
        assert!(!result.status.success(), "{host}");
    }
    let report = lab.ok("uno", &["internet", "permitir", "DEV.EJEMPLO.ORG"]);
    assert!(report.contains("apagada") && report.contains("dev.ejemplo.org"));
    let before = lab.ok("dos", &["internet"]);
    assert!(!before.contains("dev.ejemplo.org"));
    lab.ok("uno", &["internet", "bloquear", "doc.rust-lang.org"]);
    lab.ok("uno", &["internet", "automatico"]);
    let current = lab.ok("uno", &["internet"]);
    assert!(current.contains("dev.ejemplo.org") && !current.contains("doc.rust-lang.org"));
    assert_eq!(lab.ok("dos", &["internet"]), before);
    let result = lab
        .cmd("uno")
        .args(["web", "https://doc.rust-lang.org/"])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("internet permitir"));
    let report = lab.ok("uno", &["internet", "permitir", "doc.rust-lang.org"]);
    assert_eq!(report.matches("doc.rust-lang.org").count(), 1);
}
#[test]
fn retomar_odd_entre_procesos_y_archivar_el_resultado() {
    let l = Lab::new();
    l.ok("uno", &["plan", "Hacer un saludo"]);
    let doc = l.ok(
        "uno",
        &["odd", "tarea", "Saludar a Neo | El saludo dice Hola"],
    );
    assert!(doc.contains("## Specs") && doc.contains("[ ] T1") && doc.contains("## Log"));
    let r = l.cmd("uno").args(["odd", "cerrar"]).output().unwrap();
    assert!(!r.status.success());
    l.ok("uno", &["odd", "evidencia", "El saludo muestra Hola"]);
    l.ok("uno", &["odd", "verificar", "T1", "E1"]);
    l.ok("uno", &["odd", "cerrar"]);
    let report = l.ok("uno", &["odd", "ultimo"]);
    assert!(report.contains("[x] T1") && report.contains("El saludo muestra Hola"));
    assert!(!l.ok("dos", &["odd"]).contains("Hacer un saludo"));
}
#[test]
fn instalar_gentleman_solo_con_permiso_y_con_suma_correcta() {
    let lab = Lab::new();
    let src = lab.0.join("uno");
    let home = lab.0.join("home");
    let report = lab.ok("uno", &["instalar", "--gentleman"]);
    assert!(report.contains("engram"));
    if cfg!(unix) {
        assert!(report.contains("gga") && report.contains("gentle-ai"));
    }
    assert!(!home.join("datos").exists());
    fs::write(
        src.join(if cfg!(windows) {
            "engram_3.9.0_windows_amd64.zip"
        } else {
            "engram_3.9.0_linux_amd64.tar.gz"
        }),
        "datos alterados",
    )
    .unwrap();
    let output = lab
        .cmd("uno")
        .args([
            "instalar",
            "--gentleman",
            "engram",
            "--desde",
            ".",
            "--aplicar",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    if cfg!(target_arch = "x86_64") {
        assert!(String::from_utf8_lossy(&output.stderr).contains("SHA-256"));
    }
    assert!(!home.join("neo.toml").exists());
    assert_eq!(
        fs::read_dir(home.join("datos/herramientas"))
            .unwrap()
            .count(),
        0
    );
}
#[cfg(unix)]
#[test]
#[ignore = "NEO_PAQUETES apunta a una copia verificada de guardian-2.10.1"]
fn instala_una_copia_local_y_la_conserva() {
    let lab = Lab::new();
    let mirror = std::env::var("NEO_PAQUETES").unwrap();
    let args = [
        "instalar",
        "--gentleman",
        "gga",
        "--desde",
        &mirror,
        "--aplicar",
    ];
    assert!(lab.ok("uno", &args).contains("Instalado"));
    assert!(lab.ok("uno", &args).contains("Conservo"));
    assert!(lab.ok("uno", &["gentleman"]).contains("gga-2.10.1/bin/gga"));
    let custom = lab.0.join("home/neo.toml");
    fs::write(custom, "[gentleman]\nbin_gga='/usr/bin/true'\n").unwrap();
    assert!(
        lab.ok("uno", &["gentleman"])
            .contains("GGA  ·  /usr/bin/true")
    );
}
#[cfg(unix)]
#[test]
fn tmux_transmite_ruta_y_preferencias_sin_construir_una_linea_shell() {
    use std::os::unix::fs::PermissionsExt;
    let lab = Lab::new();
    let stub = lab.0.join("tmux");
    fs::write(&stub, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n").unwrap();
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o700)).unwrap();
    let project = lab.0.join("proyecto con espacios");
    fs::create_dir(&project).unwrap();
    let out = lab
        .cmd("uno")
        .env("PATH", &lab.0)
        .arg("-C")
        .arg(&project)
        .args(["tmux", "--modelo", "gguf", "--sin-animacion"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let args = stdout(&out);
    assert!(args.contains(&format!("-c\n{}\nenv\n", project.display())));
    assert!(args.contains("--modelo\ngguf\n--sin-animacion\n;\n"));
    assert!(args.contains("bind-key\ng\nsend-keys\nC-g"));
}

#[test]
fn permisos_por_carpeta_y_sin_ejecucion_por_tuberia() {
    let lab = Lab::new();
    let before = lab.ok("uno", &["permisos"]);
    assert!(before.contains("confirmar") && before.contains("Ctrl+Y"));
    assert!(
        lab.ok("uno", &["permisos", "lectura"])
            .contains("Perfil · lectura")
    );
    assert!(lab.ok("uno", &["permisos"]).contains("Perfil · lectura"));
    assert!(lab.ok("dos", &["permisos"]).contains("Perfil · confirmar"));
    for profile in ["lectura", "archivos", "confirmar"] {
        lab.ok("uno", &["permisos", profile]);
        let out = lab
            .cmd("uno")
            .args(["ejecutar", "--", "git", "--version"])
            .output()
            .unwrap();
        assert!(!out.status.success());
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(
            error.contains(if profile == "confirmar" {
                "autorización"
            } else {
                "permisos"
            }),
            "{error}"
        );
    }
    let output = lab.cmd("uno").args(["permisos", "admin"]).output().unwrap();
    assert!(!output.status.success());
}

#[test]
fn permisos_explica_el_acceso_sin_crear_archivos() {
    let lab = Lab::new();
    let report = lab.ok("uno", &["permisos"]);
    assert!(report.contains("Carpeta · ") && report.contains("Web · "));
    assert!(report.contains("leer sí"), "{report}");
    #[cfg(windows)]
    assert!(report.contains("crear archivos sí"), "{report}");
    assert!(!lab.0.join("home/datos").exists());
    assert!(fs::read_dir(lab.0.join("uno")).unwrap().next().is_none());
}

#[test]
fn automatico_es_reversible_y_no_cambia_los_permisos() {
    let l = Lab::new();
    l.ok("uno", &["permisos", "lectura"]);
    let report = l.ok("uno", &["automatico", "activar"]);
    assert!(report.contains("Web · auto") && report.contains("Engram"));
    assert!(l.ok("uno", &["permisos"]).contains("Perfil · lectura"));
    assert!(l.ok("uno", &["internet"]).contains("Web · auto"));
    assert!(l.ok("dos", &["internet"]).contains("Web · pregunta"));
    l.ok("uno", &["internet", "apagado"]);
    assert!(l.ok("uno", &["automatico"]).contains("Web · apagada"));
    let report = l.ok("uno", &["automatico", "local"]);
    assert!(report.contains("Seguimiento · activo") && report.contains("Engram · apagado"));
    let report = l.ok("uno", &["automatico", "apagar"]);
    assert!(report.contains("Seguimiento · apagado") && report.contains("Web · apagada"));
}

#[test]
fn el_zip_busca_paquetes_junto_al_binario_y_respeta_desde() {
    let original = std::path::Path::new(env!("CARGO_BIN_EXE_neo"));
    // Keep the test on the binary's filesystem. Linux can return ETXTBSY
    // when another parallel test forks during a copy of a large executable.
    let l = Lab::under(original.parent().unwrap());
    let project = l.0.join("uno");
    let home = l.0.join("home");
    let bin =
        l.0.join("dos")
            .join(format!("neo{}", std::env::consts::EXE_SUFFIX));
    #[cfg(unix)]
    fs::hard_link(original, &bin).unwrap();
    #[cfg(windows)]
    fs::copy(original, &bin).unwrap();
    let invoke = |args: &[&str]| {
        Command::new(&bin)
            .current_dir(&project)
            .env("NEO_HOME", &home)
            .args(args)
            .output()
            .unwrap()
    };
    let args = ["instalar", "--automatico"];
    // Never prefer paths inside the project to the trusted distribution.
    fs::create_dir(project.join("paquetes-neo")).unwrap();
    assert!(stdout(&invoke(&args)).contains("GitHub por HTTPS"));
    let sibling = bin.parent().unwrap().join("paquetes-neo");
    fs::create_dir(&sibling).unwrap();
    assert!(stdout(&invoke(&args)).contains(sibling.to_string_lossy().as_ref()));
    let explicit = invoke(&["instalar", "--automatico", "--desde", "mis-paquetes"]);
    assert!(stdout(&explicit).contains("Origen · mis-paquetes"));
    assert!(!home.join("neo.toml").exists());
    let incomplete = invoke(&["instalar", "--automatico", "--aplicar"]);
    assert!(!incomplete.status.success());
    let error = String::from_utf8_lossy(&incomplete.stderr);
    assert!(
        error.contains("paquetes-neo") && !error.contains("Descarga fallida"),
        "{error}"
    );
    assert!(
        !home
            .join("datos/herramientas/reintentar-automatico")
            .exists()
    );
}
#[test]
fn el_instalador_automatico_muestra_el_plan_y_conserva_el_toml() {
    let l = Lab::new();
    let plan = l.ok("uno", &["instalar", "--automatico"]);
    assert!(plan.contains("engram") && plan.contains("automátic") && plan.contains("SHA-256"));
    let file = l.0.join("home/neo.toml");
    assert!(!file.exists() && !l.0.join("home/datos").exists());
    let install = ["instalar", "--automatico", "--desde", ".", "--aplicar"];
    let out = l.cmd("uno").args(install).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("Pendiente"));
    assert!(l.ok("uno", &["internet"]).contains("Web · auto"));
    let custom = "# mantener esto\n[web]\nmodo='apagado'\n";
    fs::write(&file, custom).unwrap();
    let out = l.cmd("uno").args(install).output().unwrap();
    assert!(!out.status.success());
    assert_eq!(fs::read_to_string(&file).unwrap(), custom);
    assert!(l.ok("uno", &["internet"]).contains("Web · apagada"));
}

#[test]
fn web_directa_es_persistente_por_carpeta_y_no_activa_otros_permisos() {
    let l = Lab::new();
    let path = l.0.join("home/neo.toml");
    let config = "permisos='lectura'\n[modelo]\nmodo_local='pausa'\n[web]\nmodo='automatico'\n";
    fs::write(&path, config).unwrap();
    let report = l.ok("uno", &["internet", "directo"]);
    assert!(report.contains("Web · directa") && report.contains("sin pedir permiso"));
    assert!(!report.contains("Si el modelo agrega datos, te pregunto"));
    assert_eq!(l.ok("uno", &["internet"]), report);
    assert!(l.ok("dos", &["internet"]).contains("Web · auto"));
    assert!(l.ok("uno", &["capacidades"]).contains("Busca en internet"));
    let profile = l.ok("uno", &["automatico"]);
    assert!(profile.contains("Comandos · bloqueados") && profile.contains("Seguimiento · apagado"));
    l.ok("uno", &["automatico", "activar"]);
    assert!(l.ok("uno", &["internet"]).contains("Web · directa"));
    l.ok("uno", &["internet", "pregunta"]);
    assert!(l.ok("uno", &["internet"]).contains("Web · pregunta"));
    l.ok("uno", &["internet", "directo"]);
    l.ok("uno", &["automatico", "local"]);
    assert!(l.ok("uno", &["internet"]).contains("Web · apagada"));
    assert_eq!(fs::read_to_string(path).unwrap(), config);
}

#[test]
#[cfg(unix)]
fn doctor_hibrido_detecta_cuda_sin_pesos_ni_crear_diario_y_distingue_la_nube() {
    use std::os::unix::fs::PermissionsExt;
    let l = Lab::new();
    let probe = l.0.join("motor-gpu");
    fs::write(&probe, "#!/bin/sh\n[ \"$*\" = '--offline --list-devices' ] || exit 3\necho '  CUDA0: NVIDIA de prueba'\necho prueba >> \"$0.visitas\"\n").unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(
        l.0.join("home/neo.toml"),
        format!(
            "[modelo]\nmodo_local='hibrido'\nbinario_gpu='{}'\ncontexto=131072\nmax_tokens=32768\n",
            probe.display()
        ),
    )
    .unwrap();
    let context = l.ok("uno", &["contexto"]);
    assert!(
        context.contains("Qwen 3.6")
            && context.contains("16384 tokens")
            && context.contains("GPU + RAM")
    );
    let doctor = l.ok("uno", &["doctor", "--sin-mic"]);
    assert!(doctor.contains("CUDA0 disponible") && doctor.contains("desactivado en modo híbrido"));
    let cpu = l.ok("uno", &["--modelo", "gguf", "doctor", "--sin-mic"]);
    assert!(cpu.contains("Modo CPU") && cpu.contains("8192 tokens") && !cpu.contains("CUDA0"));
    let cloud = l.ok("uno", &["--modelo", "nvidia", "contexto"]);
    assert!(
        cloud.contains("131072 tokens") && !cloud.contains("Qwen") && !cloud.contains("GPU + RAM")
    );
    assert_eq!(
        fs::read_to_string(l.0.join("motor-gpu.visitas")).unwrap(),
        "prueba\n"
    );
    assert!(!l.0.join("home/datos").exists());
}

#[test]
fn la_pausa_se_aplica_tambien_al_elegir_un_motor_desde_la_terminal() {
    let l = Lab::new();
    let path = l.0.join("home/neo.toml");
    let config = "[modelo]\nmodo_local='pausa'\ncontexto=131072\nmax_tokens=32768\n";
    fs::write(&path, config).unwrap();
    let doctor = l.ok("uno", &["doctor", "--sin-mic"]);
    assert!(doctor.contains("Servidor local · en pausa"));
    assert!(doctor.contains("GGUF y llama-completion · en pausa"));
    assert!(!doctor.contains("inicia llama-server"));
    assert!(l.ok("uno", &["contexto"]).contains("en pausa"));
    for motor in ["auto", "servidor", "gguf"] {
        let out = l
            .cmd("uno")
            .args(["--modelo", motor, "preguntar", "texto privado"])
            .output()
            .unwrap();
        assert!(!out.status.success() && out.stdout.is_empty());
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(error.contains("en pausa") && !error.contains("texto privado"));
    }
    l.ok("uno", &["recordar", "Sigue disponible"]);
    assert!(l.ok("uno", &["memoria"]).contains("Sigue disponible"));
    assert_eq!(fs::read_to_string(&path).unwrap(), config);
    for mode in ["pausa", "cpu"] {
        fs::write(&path, config.replace("pausa", mode)).unwrap();
        let remote = l.ok("uno", &["--modelo", "nvidia", "contexto"]);
        assert!(remote.contains("131072 tokens") && remote.contains("remotos"));
        assert!(!remote.contains("pausa") && !remote.contains("CPU"));
    }
    fs::write(&path, "[modelo]\nmodo_local='incorrecto'").unwrap();
    assert!(
        !l.cmd("uno")
            .arg("contexto")
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn contexto_informa_los_limites_sin_iniciar_un_modelo() {
    let lab = Lab::new();
    let path = lab.0.join("home/neo.toml");
    fs::write(
        &path,
        "[modelo]\ncontexto = 131072\nmax_tokens = 32768\nlimite_pasos = 32\npensar = true\nahorrar_memoria = true\nhilos_maximos = 1\n",
    )
    .unwrap();
    let s = lab.ok("uno", &["contexto"]);
    for item in [
        "131072 tokens",
        "Entrada máxima · 97280 tokens",
        "Margen de formato · 1024 tokens",
        "32768 tokens",
        "Acciones por turno · 32",
        "Razonamiento · máximo",
        "GGUF local · ahorro de memoria activo · 1 hilo de CPU",
    ] {
        assert!(s.contains(item), "{s}");
    }
    assert!(!lab.0.join("home/datos").exists());
    let server = lab.ok("uno", &["--modelo", "servidor", "contexto"]);
    assert!(server.contains("El servidor aplica sus propios límites"));
    assert!(!server.contains("GGUF local"));
    let gguf = lab.ok("uno", &["--modelo", "gguf", "contexto"]);
    assert!(gguf.contains("ahorro de memoria activo") && !gguf.contains("servidor"));
    assert!(
        !lab.ok("uno", &["--modelo", "nvidia", "contexto"])
            .contains("Razonamiento")
    );
    fs::write(&path, "[modelo]\ncontexto=32768\nmax_tokens=32768").unwrap();
    let out = lab.cmd("uno").arg("contexto").output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("contexto"));
}

#[test]
fn automatico_anticipa_el_inicio_segun_el_perfil_y_el_motor() {
    let l = Lab::new();
    fs::write(
        l.0.join("home/neo.toml"),
        "[ui]\nauto_ediciones = true\n[gentleman]\nautomatico = true\n",
    )
    .unwrap();
    let active = l.ok("uno", &["automatico"]);
    assert!(active.contains("Al abrir el chat · ediciones automáticas"));
    assert!(active.contains("Comandos · pedir permiso"));
    let cloud = l.ok("uno", &["--modelo", "nvidia", "automatico"]);
    assert!(!cloud.contains("ediciones automáticas"));
    l.ok("uno", &["permisos", "archivos"]);
    let files = l.ok("uno", &["automatico"]);
    assert!(files.contains("ediciones automáticas") && files.contains("Comandos · bloqueados"));
    l.ok("uno", &["permisos", "lectura"]);
    let read = l.ok("uno", &["automatico"]);
    assert!(read.contains("solo lectura") && !read.contains("ediciones automáticas"));
    assert!(
        !l.ok("dos", &["automatico", "apagar"])
            .contains("ediciones automáticas")
    );
}

#[test]
fn capacidades_distingue_consulta_edicion_y_pasarela() {
    let l = Lab::new();
    let normal = l.ok("uno", &["capacidades"]);
    assert!(normal.contains("Crear y editar") && normal.contains("Ejecutar programas"));
    l.ok("uno", &["permisos", "lectura"]);
    let read = l.ok("uno", &["capacidades"]);
    assert!(
        read.contains("leer archivos")
            && !read.contains("Crear y editar")
            && !read.contains("Ejecutar programas")
    );
    let remote = l.ok("dos", &["--modelo", "nvidia", "capacidades"]);
    assert!(
        remote.contains("autorización")
            && !remote.contains("skills disponibles")
            && !remote.contains("Web ·")
    );
}
