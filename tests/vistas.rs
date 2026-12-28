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
