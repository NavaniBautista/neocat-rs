use crossterm::event::{KeyCode as C, KeyEvent as K, KeyEventKind, KeyModifiers as M};
use neocat_rs::{
    access::Profile,
    agent::{Mood, Permission, PermissionKind},
    config::{Config, Motor},
    store::{Journal, Project},
    ui::{
        app::{App, Kind, Overlay},
        screen::{Frame, Hit, width},
        view::view,
    },
};
fn app() -> App {
    let p = Project {
        root: "/prueba".into(),
        state: "/prueba".into(),
        key: "demo".into(),
        name: "árbol-🐱".into(),
    };
    App::new(p, Config::default(), Journal::default(), false)
}
#[test]
fn ancho_del_editor_y_permiso_visibles() {
    let mut a = app();
    let text = "línea 1\n🎵 ñ 🧑‍💻\n".repeat(7);
    for (w, h) in [
        (1, 1),
        (9, 25),
        (24, 20),
        (25, 10),
        (30, 12),
        (35, 18),
        (44, 19),
        (58, 20),
        (66, 24),
        (75, 26),
        (76, 24),
        (80, 24),
        (90, 20),
        (120, 42),
        (220, 60),
    ] {
        a.panel = None;
        a.input.set(text.clone());
        let screen = view(&a, w, h, false);
        if w < 25 || h < 10 {
            assert!(screen.cursor.is_none());
            continue;
        }
        let (x, y) = screen.cursor.unwrap();
        assert!(x < w && y < h);
        for row in screen.plain().lines() {
            assert!(width(row) <= w, "{row:?} supera {w}");
        }
        let (reply, _) = tokio::sync::oneshot::channel();
        a.panel = Some(Overlay::Consent(Permission {
            kind: PermissionKind::File,
            title: "¿Ejecuto?".into(),
            detail: "+nueva versión\n".repeat(90),
            reply,
        }));
        a.mood = Mood::Ask;
        let f = view(&a, w, h, false);
        assert!(f.plain().contains("Ctrl+Y"));
        assert!(f.plain().contains("Rechazar"));
        assert!(f.cursor.is_none());
        assert!(f.scroll_max > 0);
        assert!(f.zones.iter().any(|z| z.action == Hit::Reject));
        a.panel = Some(Overlay::Models { index: 3 });
        assert!(view(&a, w, h, false).plain().contains("NVIDIA"));
        a.panel = Some(Overlay::Text {
            title: "Teclado".into(),
            body: text.clone(),
        });
        assert!(view(&a, w, h, true).plain().contains("Volver"));
    }
}
#[test]
fn el_seguimiento_abre_su_panel_y_respeta_el_espacio_y_el_modelo() {
    let mut a = app();
    a.cfg.gentleman.automatico = true;
    a.cfg.gentleman.engram = true;
    a.cfg.ui.reduced_motion = true;
    a.project.name = "proyecto con un nombre largo y acentos áéíóú".repeat(4);
    a.journal.plan("Importar fechas").unwrap();
    neocat_rs::odd::handle(&mut a.journal, "tarea Leer fechas | prueba de calendario").unwrap();
    for pending in [true, false] {
        a.journal.notebook.pending = pending;
        for cols in [25, 32, 40, 55, 60, 64, 80, 120] {
            let frame = view(&a, cols, 24, false);
            let status = frame.zones.iter().find(|r| r.action == Hit::Tracking);
            if cols >= 80 {
                let hit = status.unwrap();
                let name = if pending {
                    "Engram pendiente"
                } else {
                    "Seguimiento"
                };
                assert!(frame.plain().contains(name));
                assert_eq!(frame.hit(hit.x, hit.y), Some(Hit::Tracking));
                a.hit(Hit::Tracking).unwrap();
                let Some(Overlay::Text { body, .. }) = a.panel.take() else {
                    panic!()
                };
                assert!(body.contains("Importar fechas") && body.contains("0 de 1"));
            }
            let model = frame.zones.iter().find(|r| r.action == Hit::Model).unwrap();
            if let Some(hit) = status {
                assert!(hit.x + hit.w < model.x);
            }
            assert!(frame.plain().lines().all(|l| width(l) <= cols));
        }
    }
    a.cfg.modelo.motor = neocat_rs::config::Motor::Nvidia;
    let frame = view(&a, 120, 34, true);
    assert!(!frame.zones.iter().any(|r| r.action == Hit::Tracking));
}
#[test]
fn bajo_movimiento_y_gato_con_teclado() {
    let mut a = app();
    a.cfg.ui.reduced_motion = true;
    for (w, h) in [(120, 34), (80, 24), (42, 20)] {
        for m in [Mood::Think, Mood::Type, Mood::Happy, Mood::Pet, Mood::Idle] {
            a.mood = m;
            a.tick = 0;
            let frame = view(&a, w, h, false);
            a.tick = 37;
            assert!(frame == view(&a, w, h, false));
            let hit = frame
                .zones
                .iter()
                .find(|z| z.action == Hit::Cat && z.h > 1)
                .unwrap();
            assert_eq!(frame.hit(hit.x + 3, hit.y + 1), Some(Hit::Cat));
        }
    }
    a.add(Kind::Cat, "Fin del turno");
    a.show_cat = false;
    assert!(view(&a, 42, 19, true).plain().contains("Fin del turno"));
}
#[test]
fn no_acepta_por_voz_ni_con_enter() {
    let mut a = app();
    let (reply, mut rx) = tokio::sync::oneshot::channel();
    a.panel = Some(Overlay::Consent(Permission {
        kind: PermissionKind::File,
        title: "¿Ejecuto?".into(),
        detail: "cargo test".into(),
        reply,
    }));
    let frame = view(&a, 100, 26, false);
    a.paste("sí\n\u{19}").unwrap();
    for c in [C::F(9), C::Enter, C::Char('y'), C::Char('s')] {
        a.key(K::new(c, M::NONE), &frame).unwrap();
        assert!(matches!(
            rx.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty)
        ));
    }
    a.key(K::new(C::Esc, M::NONE), &frame).unwrap();
    assert!(!rx.try_recv().unwrap());
}

fn button(frame: &Frame, action: Hit) -> Hit {
    let z = frame.zones.iter().find(|z| z.action == action).unwrap();
    assert!(z.x + z.w <= frame.w && z.y + z.h <= frame.h);
    for x in z.x..z.x + z.w {
        assert_eq!(frame.hit(x, z.y), Some(action));
    }
    frame.hit(z.x + z.w / 2, z.y).unwrap()
}

#[test]
fn los_botones_de_auto_se_pueden_usar_en_una_terminal_estrecha_y_sin_color() {
    let mut a = app();
    a.cfg.ui.reduced_motion = true;
    a.cfg.voz.enviar = true;
    a.cfg.gentleman.engram = true;
    a.cfg.modelo.pensar = true;
    a.input.set("Conserva este borrador".into());
    for (w, h) in [
        (25, 10),
        (28, 12),
        (32, 15),
        (40, 18),
        (53, 20),
        (66, 22),
        (75, 24),
        (80, 24),
        (82, 22),
        (87, 24),
        (94, 25),
        (102, 26),
        (117, 31),
        (128, 36),
    ] {
        for mono in [true, false] {
            let idle = view(&a, w, h, mono);
            assert!(idle.plain().contains("F8 Auto"));
            a.hit(button(&idle, Hit::Auto)).unwrap();
            let panel = view(&a, w, h, mono);
            assert!(panel.cursor.is_none() && panel.plain().contains("Activar"));
            assert!(panel.plain().lines().all(|l| width(l) <= w));
            a.hit(button(&panel, Hit::Close)).unwrap();
            assert!(!a.auto_active());
            a.hit(button(&idle, Hit::Auto)).unwrap();
            a.hit(button(&panel, Hit::EnableAuto)).unwrap();
            assert!(a.auto_active());
            let active = view(&a, w, h, mono);
            let label = if w >= 53 {
                "F8 Auto activo"
            } else {
                "F8 Auto ✓"
            };
            assert!(active.plain().contains(label) && !active.plain().contains("F9 auto"));
            assert!(active.plain().lines().all(|l| width(l) <= w));
            for action in [Hit::Voice, Hit::Submit] {
                button(&active, action);
            }
            a.hit(button(&active, Hit::Auto)).unwrap();
            assert!(!a.auto_active());
            assert_eq!(a.input.text, "Conserva este borrador");
        }
    }
}

#[test]
fn f8_exige_una_decision_explicita_y_se_revoca_al_cambiar_de_modo_o_modelo() {
    let mut a = app();
    let key = |a: &mut App, k| a.key(k, &view(a, 80, 24, true)).unwrap();
    let f8 = K::new(C::F(8), M::NONE);
    let yes = K::new(C::Char('y'), M::CONTROL);
    key(&mut a, f8);
    a.paste("sí\n\u{19}").unwrap();
    for k in [
        K::new(C::Enter, M::NONE),
        K::new(C::Char('y'), M::NONE),
        K::new(C::Char('y'), M::CONTROL | M::ALT),
        K::new_with_kind(C::Char('y'), M::CONTROL, KeyEventKind::Repeat),
        K::new_with_kind(C::Char('y'), M::CONTROL, KeyEventKind::Release),
        K::new(C::F(9), M::NONE),
    ] {
        key(&mut a, k);
        assert!(matches!(a.panel, Some(Overlay::Auto { .. })) && !a.auto_active());
    }
    key(&mut a, yes);
    assert!(a.auto_active());
    let restored = App::new(a.project.clone(), a.cfg.clone(), a.journal.clone(), false);
    assert!(!restored.auto_active());
    a.hit(Hit::Read).unwrap();
    a.hit(Hit::Read).unwrap();
    assert!(!a.auto_active());
    for index in [1, 2, 3] {
        key(&mut a, f8);
        key(&mut a, yes);
        assert!(a.auto_active());
        a.hit(Hit::Model).unwrap();
        a.hit(Hit::Select(index)).unwrap();
        assert!(!a.auto_active());
    }
    assert_eq!(a.cfg.modelo.motor, Motor::Nvidia);
    key(&mut a, f8);
    assert!(matches!(a.panel, Some(Overlay::Text { .. })));
    assert!(!a.auto_active());
}

#[test]
fn auto_respeta_el_perfil_y_el_tipo_incluso_si_el_titulo_parece_una_edicion() {
    let mut a = app();
    let visible = |a: &App| {
        view(a, 100, 24, false)
            .zones
            .iter()
            .any(|r| r.action == Hit::Auto)
    };
    a.cfg.permisos = Profile::Lectura;
    assert!(!visible(&a));
    a.cfg.permisos = Profile::Archivos;
    a.hit(Hit::Auto).unwrap();
    let Some(Overlay::Auto { body, .. }) = &a.panel else {
        panic!()
    };
    assert!(body.contains("comandos seguirán bloqueados"));
    a.hit(Hit::Close).unwrap();
    for (kind, allowed) in [
        (PermissionKind::File, true),
        (PermissionKind::Program, false),
        (PermissionKind::Memory, false),
        (PermissionKind::Web, true),
        (PermissionKind::Manual, false),
        (PermissionKind::Demo, false),
    ] {
        let (reply, mut rx) = tokio::sync::oneshot::channel();
        a.panel = Some(Overlay::Consent(Permission {
            kind,
            title: "¿Guardo este cambio?".into(),
            detail: "Crear nota.txt".into(),
            reply,
        }));
        assert_eq!(visible(&a), allowed, "{kind:?}");
        a.hit(Hit::Auto).unwrap();
        if allowed {
            a.hit(Hit::Close).unwrap();
        }
        assert!(matches!(a.panel, Some(Overlay::Consent(_))));
        a.hit(Hit::Reject).unwrap();
        assert!(!rx.try_recv().unwrap());
    }
}
#[test]
fn neo_sigue_presente_en_vistas_estrechas_y_sin_color() {
    let mut a = app();
    a.add(Kind::Cat, "Reviso la solicitud");
    for m in [Mood::Ask, Mood::Error, Mood::Pet, Mood::Test, Mood::Happy] {
        a.mood = m;
        let face = neocat_rs::ui::cat::tiny(m);
        assert_eq!(width(face), 6);
        for (w, h, mono) in [(36, 15, false), (32, 10, true), (104, 30, true)] {
            let f = view(&a, w, h, mono);
            assert!(f.plain().contains(face));
            if mono {
                assert!(!f.plain().contains('▀'));
            }
        }
    }
}

#[test]
fn f3_acerca_el_retrato_y_conserva_el_borrador_y_el_historial() {
    let mut a = app();
    a.cfg.ui.reduced_motion = true;
    a.input.set("Todavía estoy escribiendo 🐾".into());
    a.add(Kind::Cat, "Mensaje anterior");
    a.scroll = 2;
    for (w, h) in [(25, 10), (34, 80), (42, 20), (80, 24), (120, 34), (220, 60)] {
        for mono in [false, true] {
            let before = view(&a, w, h, mono);
            a.key(K::new(C::F(3), M::NONE), &before).unwrap();
            let zoom = view(&a, w, h, mono);
            let region = zoom
                .zones
                .iter()
                .find(|r| r.action == Hit::Cat && r.h > 1)
                .unwrap();
            assert!(zoom.cursor.is_none() && a.portrait_open());
            assert_eq!(region.w, region.h * 2);
            assert!(region.x + region.w <= w && region.y + region.h < h);
            assert!(zoom.plain().lines().all(|s| width(s) <= w));
            assert_eq!(
                zoom.hit(region.x + region.w / 2, region.y + region.h / 2),
                Some(Hit::Cat)
            );
            a.wheel(true, &zoom);
            a.key(K::new(C::PageDown, M::NONE), &zoom).unwrap();
            a.paste("No debe sustituir el borrador").unwrap();
            a.key(K::new(C::Esc, M::NONE), &zoom).unwrap();
            assert!(!a.portrait_open() && !a.quit);
            assert_eq!(a.scroll, 2);
            assert_eq!(a.input.text, "Todavía estoy escribiendo 🐾");
            assert!(view(&a, w, h, mono) == before);
        }
    }
    a.hit(Hit::Zoom).unwrap();
    a.hit(Hit::Cat).unwrap();
    assert_eq!(a.mood, Mood::Pet);
    let zoom = view(&a, 80, 24, false);
    assert!(zoom.plain().contains("Prrrr"));
    a.hit(button(&zoom, Hit::Close)).unwrap();
    assert!(!a.portrait_open() && !a.quit);
}

#[test]
fn la_terminal_vertical_muestra_a_neo_encima_de_la_conversacion_y_del_permiso() {
    let mut a = app();
    a.add(Kind::Cat, "Sigo aquí");
    let chat = view(&a, 34, 80, false);
    let portrait = chat
        .zones
        .iter()
        .find(|r| r.action == Hit::Cat && r.h > 1)
        .unwrap();
    assert_eq!((portrait.w, portrait.h), (34, 17));
    assert!(
        chat.plain()
            .lines()
            .skip(portrait.y + portrait.h)
            .any(|s| s.contains("Sigo aquí"))
    );
    assert!(chat.plain().contains(['▚', '▖', '▗', '▌']));
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    a.mood = Mood::Ask;
    a.panel = Some(Overlay::Consent(Permission {
        kind: PermissionKind::File,
        title: "¿Guardo?".into(),
        detail: "Editar saludo.txt".into(),
        reply,
    }));
    let consent = view(&a, 34, 80, false);
    assert!(
        consent
            .zones
            .iter()
            .any(|r| r.action == Hit::Cat && r.h > 1)
    );
    assert!(consent.plain().contains("Editar saludo.txt"));
    a.key(K::new(C::F(3), M::NONE), &consent).unwrap();
    assert!(matches!(a.panel, Some(Overlay::Consent(_))));
    assert!(matches!(
        answer.try_recv(),
        Err(tokio::sync::oneshot::error::TryRecvError::Empty)
    ));
    a.hit(button(&consent, Hit::Reject)).unwrap();
    assert!(!answer.try_recv().unwrap());
}

#[test]
fn web_directa_se_ve_en_pausa_y_conserva_los_borradores_que_no_son_busquedas() {
    use neocat_rs::config::{Internet, LocalMode};
    let mut cfg = Config::default();
    cfg.modelo.modo_local = LocalMode::Pausa;
    cfg.web.modo = Internet::Directo;
    cfg.ui.reduced_motion = true;
    let mut a = App::new(app().project, cfg, Journal::default(), false);
    for (w, h) in [(25, 10), (34, 20), (55, 22), (76, 25), (110, 30), (127, 36)] {
        let f = view(&a, w, h, true);
        let screen = f.plain();
        assert!(screen.lines().all(|line| width(line) <= w));
        assert!(screen.contains("F2") && !a.auto_active());
        if w >= 34 {
            assert!(screen.contains("Busca en internet"), "{screen}");
        }
        if w >= 76 {
            assert!(screen.contains("Web directa") && screen.contains("Enter buscar"));
            assert!(f.zones.iter().any(|z| z.action == Hit::Web));
        }
        for draft in [
            "No busques en internet",
            "/revisar Busca en internet Tokio",
            "Hola",
        ] {
            a.input.set(draft.into());
            a.key(K::new(C::Enter, M::NONE), &view(&a, w, h, true))
                .unwrap();
            assert!(!a.busy() && a.panel.is_some());
            a.key(K::new(C::Esc, M::NONE), &view(&a, w, h, true))
                .unwrap();
            assert_eq!(a.input.text, draft);
            a.input.set(String::new());
        }
    }
}

#[test]
fn qwen_aparece_en_la_cabecera_y_en_f2_sin_confundir_cuda_con_la_nube() {
    use neocat_rs::config::LocalMode;
    for local in [
        LocalMode::Normal,
        LocalMode::Pausa,
        LocalMode::Cpu,
        LocalMode::Hibrido,
    ] {
        let mut a = app();
        a.cfg.modelo.modo_local = local;
        a.cfg.ui.reduced_motion = true;
        a.input.set("Borrador local".into());
        for (w, h) in [(25, 10), (32, 16), (40, 18), (64, 21), (80, 24), (120, 34)] {
            let f = view(&a, w, h, true);
            let name = if w < 32 { "Qwen" } else { "Qwen 3.6" };
            assert!(f.plain().contains(name), "{}", f.plain());
            assert!(f.plain().lines().all(|s| width(s) <= w));
            a.key(K::new(C::F(2), M::NONE), &f).unwrap();
            let selector = view(&a, w, h, true);
            let text = selector.plain();
            assert!(
                text.lines().filter(|l| l.contains("Qwen")).count() >= 2,
                "{text}"
            );
            assert!(text.contains("NVIDIA"));
            if local == LocalMode::Hibrido {
                assert!(
                    text.contains("Qwen 3.6 · CPU") && text.contains("Qwen 3.6 · GPU"),
                    "{text}"
                );
                assert!(!text.contains("Servidor"));
                a.key(K::new(C::Down, M::NONE), &selector).unwrap();
                a.key(K::new(C::Enter, M::NONE), &selector).unwrap();
                assert!(a.cfg.modelo.cpu_only());
                a.hit(Hit::Model).unwrap();
                a.hit(button(&view(&a, w, h, false), Hit::Select(2)))
                    .unwrap();
                assert_eq!(a.cfg.modelo.motor, Motor::Nvidia);
                a.hit(Hit::Model).unwrap();
                assert!(view(&a, w, h, false).plain().contains("Qwen 3.6 · GPU"));
                a.key(K::new(C::Down, M::NONE), &selector).unwrap();
                a.key(K::new(C::Enter, M::NONE), &selector).unwrap();
                assert!(a.cfg.modelo.hybrid());
            } else {
                a.hit(Hit::Close).unwrap();
            }
            assert_eq!(a.input.text, "Borrador local");
            assert!(!a.busy() && a.panel.is_none());
        }
    }
    let mut a = app();
    a.cfg.modelo.nombre = "Otro modelo local".into();
    a.cfg.modelo.modo_local = LocalMode::Pausa;
    a.hit(Hit::Model).unwrap();
    let screen = view(&a, 110, 30, false).plain();
    assert!(screen.contains("Otro modelo local") && !screen.contains("Qwen"));
}

#[test]
fn la_pausa_conserva_el_editor_y_el_modo_de_consulta_al_cambiar_de_modelo() {
    use neocat_rs::config::LocalMode;
    let mut cfg = Config::default();
    cfg.modelo.modo_local = LocalMode::Pausa;
    cfg.modelo.contexto = 131072;
    cfg.gentleman.automatico = true;
    cfg.ui.auto_ediciones = true;
    cfg.ui.reduced_motion = true;
    cfg.voz.enviar = true;
    let mut a = App::new(app().project, cfg, Journal::default(), false);
    for (w, h) in [(25, 10), (34, 80), (40, 19), (80, 24), (120, 36)] {
        let key = |a: &mut App, code| a.key(K::new(code, M::NONE), &view(a, w, h, false)).unwrap();
        let f = view(&a, w, h, false);
        assert!(f.plain().to_lowercase().contains("pausa") && f.plain().contains("F2"));
        assert!(f.plain().lines().all(|l| width(l) <= w));
        assert!(!a.auto_active() && !f.plain().contains("128K"));
        assert!(!f.plain().contains("F9 auto"));
        for draft in [
            "Hola, Neo",
            " /consulta  ¿Qué hay?   ",
            "/revisar",
            "/revisar --probar",
            "/gga",
        ] {
            a.input.set(draft.into());
            a.input.left();
            let cursor = a.input.cursor;
            key(&mut a, C::Enter);
            assert!(!a.busy() && a.journal.history.is_empty());
            assert!(view(&a, w, h, true).plain().contains("Sin enviar"));
            key(&mut a, C::Esc);
            assert_eq!(a.input.text, draft);
            assert_eq!(a.input.cursor, cursor);
        }
        a.input.set("/consulta mi pregunta".into());
        key(&mut a, C::F(2));
        let options = view(&a, w, h, true).plain();
        assert!(options.contains("GGUF en pausa") && options.contains("NVIDIA"));
        key(&mut a, C::Up);
        key(&mut a, C::Enter);
        assert_eq!(a.cfg.modelo.motor, Motor::Nvidia);
        assert!(!a.busy() && a.panel.is_none());
        assert_eq!(a.input.text, "/consulta mi pregunta");
        a.hit(Hit::Model).unwrap();
        a.hit(Hit::Select(0)).unwrap();
        assert_eq!(a.cfg.modelo.motor, Motor::Auto);
        assert_eq!(a.input.text, "/consulta mi pregunta");
    }
}

#[test]
fn el_contexto_se_abre_desde_la_cabecera_sin_perder_el_borrador() {
    let mut a = app();
    a.cfg.modelo.contexto = 131072;
    a.cfg.modelo.max_tokens = 32768;
    a.cfg.modelo.ahorrar_memoria = true;
    a.cfg.gentleman.automatico = true;
    a.input.set("Seguimos aquí".into());
    for (w, h) in [(34, 80), (40, 16), (58, 18), (80, 24), (120, 36)] {
        let f = view(&a, w, h, false);
        assert!(f.plain().contains("128K"));
        assert!(f.plain().lines().all(|l| width(l) <= w));
        a.hit(button(&f, Hit::Context)).unwrap();
        let panel = view(&a, w, h, false).plain();
        assert!(panel.contains("131072"));
        if w >= 58 {
            assert!(panel.contains("ahorro de memoria activo") && panel.contains("CPU"));
        }
        a.hit(Hit::Close).unwrap();
        assert_eq!(a.input.text, "Seguimos aquí");
    }
    a.cfg.modelo.motor = Motor::Nvidia;
    assert!(
        !view(&a, 80, 24, false)
            .zones
            .iter()
            .any(|r| r.action == Hit::Context)
    );
}

#[test]
fn edicion_al_inicio_solo_para_el_chat_local_habilitado() {
    let mut config = Config::default();
    config.ui.auto_ediciones = true;
    config.gentleman.automatico = true;
    config.voz.enviar = true;
    let start = |c: Config, j: Journal, demo| App::new(app().project, c, j, demo);
    let mut a = start(config.clone(), Journal::default(), false);
    assert!(a.edits_only() && a.auto_active());
    for (w, h) in [(25, 10), (34, 80), (53, 19), (110, 30)] {
        let f = view(&a, w, h, false);
        assert!(f.plain().contains(if w < 53 {
            "F8 Edit ✓"
        } else {
            "F8 Auto editar"
        }));
        if w == 25 {
            assert!(f.plain().contains("F8 vuelve al modo manual."));
        }
        button(&f, Hit::Auto);
        assert!(f.plain().lines().all(|l| width(l) <= w));
    }
    a.hit(Hit::Read).unwrap();
    a.hit(Hit::Read).unwrap();
    assert!(!a.auto_active());
    let journal = Journal {
        permisos: Some(Profile::Lectura),
        ..Default::default()
    };
    assert!(!start(config.clone(), journal, false).auto_active());
    assert!(!start(config.clone(), Journal::default(), true).auto_active());
    let journal = Journal {
        automation: Some(neocat_rs::config::Automation::Apagar),
        ..Default::default()
    };
    assert!(!start(config.clone(), journal, false).auto_active());
    config.modelo.motor = Motor::Nvidia;
    assert!(!start(config, Journal::default(), false).auto_active());
}

#[test]
fn seguimiento_informa_solo_los_permisos_de_la_sesion_abierta() {
    let mut cfg = Config::default();
    cfg.gentleman.automatico = true;
    cfg.ui.auto_ediciones = true;
    let mut a = App::new(app().project, cfg, Journal::default(), false);
    let report = |a: &mut App| {
        a.hit(Hit::Tracking).unwrap();
        let Some(Overlay::Text { body, .. }) = a.panel.take() else {
            panic!("Falta la vista de seguimiento");
        };
        assert!(!body.contains("Al abrir el chat"));
        body
    };
    let edits = report(&mut a);
    assert!(edits.contains("Ediciones automáticas") && edits.contains("Comandos · pedir permiso"));
    a.hit(Hit::Auto).unwrap();
    let manual = report(&mut a);
    assert!(manual.contains("Permisos manuales") && !manual.contains("Ediciones automáticas"));
    a.hit(Hit::Auto).unwrap();
    a.hit(Hit::EnableAuto).unwrap();
    let session = report(&mut a);
    assert!(session.contains("Comandos · automáticos") && !session.contains("pedir permiso"));
    a.hit(Hit::Read).unwrap();
    assert!(!report(&mut a).contains("Comandos · automáticos"));
}

#[test]
fn el_historial_se_ajusta_al_ancho_y_se_invalida_al_cambiar_de_conversacion() {
    let mut a = app();
    a.cfg.ui.reduced_motion = true;
    a.add(Kind::User, "Texto con acentos, espacios y 🐈. ".repeat(160));
    a.add(Kind::Cat, "SOLO-LOCAL");
    let wide = view(&a, 120, 30, false);
    assert!(wide.plain().contains("SOLO-LOCAL"));
    assert!(view(&a, 40, 20, true).scroll_max > wide.scroll_max);
    assert!(view(&a, 120, 30, false) == wide);
    a.streaming = "PARCIAL".into();
    let streaming = view(&a, 120, 30, false);
    assert!(streaming.plain().contains("PARCIAL"));
    assert!(view(&a, 120, 30, false) == streaming);
    a.streaming.clear();
    assert!(view(&a, 120, 30, false) == wide);
    a.add(Kind::Cat, "Respuesta completa");
    let newer = view(&a, 120, 30, false);
    assert!(newer.plain().contains("Respuesta completa"));
    a.journal.history.push(neocat_rs::store::Turn {
        remote: true,
        time: 0,
        user: "SOLO-NUBE".into(),
        reply: "Entendido".into(),
        activity: vec![],
    });
    a.hit(Hit::Model).unwrap();
    a.key(K::new(C::Up, M::NONE), &newer).unwrap();
    a.key(K::new(C::Enter, M::NONE), &newer).unwrap();
    let remote = view(&a, 120, 30, false).plain();
    assert!(remote.contains("SOLO-NUBE") && !remote.contains("SOLO-LOCAL"));
}

#[test]
fn el_editor_admite_un_documento_largo_y_rechaza_el_exceso_sin_cortarlo() {
    let mut a = app();
    let long = "Línea con acento y una tarea pendiente.\n".repeat(3000);
    a.paste(&long).unwrap();
    assert!(a.input.text.len() > 92000);
    assert!(
        a.paste(&"x".repeat(neocat_rs::model::MAX_REQUEST_BYTES))
            .is_err()
    );
    assert_eq!(a.input.text, long);
    let f = view(&a, 80, 24, false);
    let (x, y) = f.cursor.unwrap();
    assert!(x < 80 && y < 24);
}
