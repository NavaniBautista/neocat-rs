use neocat_rs::{
    agent::Mood,
    ui::{brand, cat, svg},
};
use std::{fmt::Write, fs};
fn main() -> anyhow::Result<()> {
    use Mood::*;
    fs::create_dir_all("target")?;
    let mut grid = String::from(
        "<svg xmlns='http://www.w3.org/2000/svg' width='1200' height='930' viewBox='0 0 1200 930' role='img' aria-label='Doce estados del gato de NeoCat'><rect width='1200' height='930' fill='#101320'/>",
    );
    for (i, m) in [
        Idle, Think, Read, Type, Test, Listen, Transcribe, Ask, Happy, Error, Pet, Sleep,
    ]
    .iter()
    .enumerate()
    {
        let x = 300 * (i % 4);
        let y = 310 * (i / 4);
        writeln!(grid,"<g transform='translate({x} {y})'><g transform='translate(30 8) scale(2.4)' shape-rendering='crispEdges'>{}</g><text x='150' y='277' font-family='monospace' font-size='18' font-weight='bold' fill='#fff2d9' text-anchor='middle'>{}</text></g>",svg::pixels(&cat::portrait(100,*m,0,true,0)),m.name()).unwrap();
    }
    grid.push_str("</svg>");
    fs::write("target/gestos.svg", grid)?;
    use neocat_rs::{
        agent::{Permission, PermissionKind},
        config::Config,
        store::{Journal, Project},
        ui::{
            app::{App, Kind, Overlay},
            screen::Hit,
            view::view,
        },
    };
    let p = Project {
        root: "/ejemplo".into(),
        state: "/ejemplo".into(),
        key: "ejemplo".into(),
        name: "mi-proyecto".into(),
    };
    let mut app = App::new(p, Config::default(), Journal::default(), false);
    for (w, h) in [
        (160, 60),
        (120, 34),
        (104, 28),
        (80, 24),
        (66, 22),
        (42, 20),
        (34, 80),
        (28, 12),
    ] {
        let frame = view(&app, w, h, false);
        fs::write(
            format!("target/home-{w}.svg"),
            svg::terminal(&frame, "NeoCat"),
        )?;
    }
    app.hit(Hit::Zoom)?;
    for (w, h) in [(80, 24), (120, 34), (34, 80)] {
        fs::write(
            format!("target/zoom-{w}.svg"),
            svg::terminal(&view(&app, w, h, false), "Neo de cerca"),
        )?;
    }
    app.hit(Hit::Close)?;
    app.mood = Mood::Ask;
    app.add(Kind::User, "Cambia el saludo de Sol a Luna.");
    app.add(Kind::Tool, "leer · saludo.txt");
    app.message = "Esperando tu decisión".into();
    let (reply, _) = tokio::sync::oneshot::channel();
    app.panel = Some(Overlay::Consent(Permission {
        kind: PermissionKind::File,
        title: "¿Guardo este cambio?".into(),
        detail: "Editar saludo.txt\n@@ línea 1 @@\n-Buenas noches, Sol.\n+Buenas noches, Luna."
            .into(),
        reply,
    }));
    for (w, h) in [(112, 30), (80, 24), (36, 15)] {
        let f = view(&app, w, h, false);
        fs::write(
            format!("target/permiso-{w}.svg"),
            svg::terminal(&f, "Neo propone una edición"),
        )?;
    }
    app.hit(Hit::Auto)?;
    for (w, h) in [(112, 30), (80, 24), (36, 15), (25, 10)] {
        let f = view(&app, w, h, false);
        fs::write(
            format!("target/auto-{w}.svg"),
            svg::terminal(&f, "Activar los permisos automáticos desde una propuesta"),
        )?;
    }
    app.hit(Hit::Close)?;
    app.panel = None;
    app.mood = Mood::Happy;
    app.message = "Turno terminado".into();
    app.add(Kind::Tool, "Guardado · saludo.txt");
    app.add(
        Kind::Cat,
        "Listo. Cambié el saludo en saludo.txt.\n\n+Buenas noches, Luna.",
    );
    for (w, h) in [(112, 30), (80, 24), (36, 16), (34, 80)] {
        let f = view(&app, w, h, false);
        fs::write(
            format!("target/chat-{w}.svg"),
            svg::terminal(&f, "Neo terminó una edición"),
        )?;
    }
    if std::env::args().any(|s| s == "--docs") {
        fs::create_dir_all("docs")?;
        for (src, dest) in [
            ("home-120", "inicio"),
            ("permiso-112", "permiso"),
            ("auto-112", "automatico"),
            ("chat-80", "resultado"),
        ] {
            fs::copy(format!("target/{src}.svg"), format!("docs/{dest}.svg"))?;
        }
        fs::write("docs/portada.svg", cover())?;
        fs::write("docs/favicon.svg", svg::icon())?;
        for (file, moods) in [
            (
                "poses",
                [
                    ("hola", Idle),
                    ("voz", Listen),
                    ("texto", Transcribe),
                    ("pensar", Think),
                ],
            ),
            (
                "trabajo",
                [
                    ("leer", Read),
                    ("escribir", Type),
                    ("probar", Test),
                    ("permiso", Ask),
                ],
            ),
            (
                "descanso",
                [
                    ("listo", Happy),
                    ("error", Error),
                    ("mimos", Pet),
                    ("siesta", Sleep),
                ],
            ),
        ] {
            fs::write(format!("docs/{file}.svg"), strip(&moods))?;
        }
    }
    Ok(())
}
fn strip(moods: &[(&str, Mood)]) -> String {
    let title = moods
        .iter()
        .map(|(_, m)| m.name())
        .collect::<Vec<_>>()
        .join(", ");
    let mut sheet = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' viewBox='0 0 1200 302' width='1200' height='302' role='img' aria-label='{title}'><rect width='1200' height='302' fill='#101320'/>"
    );
    let base = cat::portrait(cat::SIDE, Mood::Idle, 0, true, 0);
    writeln!(sheet, "<defs><g id='neo'>{}</g></defs>", svg::pixels(&base)).unwrap();
    for (i, (id, m)) in moods.iter().enumerate() {
        let x = i * 300;
        let label = m.name();
        let color = neocat_rs::ui::view::accent(*m);
        let pose = cat::portrait(cat::SIDE, *m, 0, true, 0);
        let changes = patch(&base, &pose);
        writeln!(sheet,"<g id='pose-{id}' transform='translate({x} 0)'><title>{label}</title><g transform='translate(30 6) scale(2.4)' shape-rendering='crispEdges'><use xlink:href='#neo'/>{changes}</g><text x='150' y='278' fill='#{color:06x}' font-family='DejaVu Sans Mono,monospace' font-weight='bold' font-size='22' text-anchor='middle'>{label}</text></g>").unwrap();
    }
    sheet.push_str("</svg>\n");
    sheet
}

// Keep the full original visible behind each pose. Cover any part of the
// silhouette that moves away with the exact background color.
fn patch(base: &cat::Sprite, sprite: &cat::Sprite) -> String {
    let mut changes = sprite.clone();
    for (px, original) in changes.0.iter_mut().flatten().zip(base.0.iter().flatten()) {
        if *px == *original {
            *px = 0;
        } else if *px == 0 {
            *px = cat::NIGHT;
        }
    }
    svg::pixels(&changes)
}

fn cover() -> String {
    let mut doc = String::from(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 1240 440' width='1240' height='440' role='img' aria-labelledby='titulo descripcion'><title id='titulo'>NeoCat</title><desc id='descripcion'>Neo, un gato atigrado de ojos dorados, parpadea y mueve las orejas. Código y voz en tu terminal.</desc><rect width='1240' height='440' fill='#101320'/>",
    );
    // Reuse each unique pose. One tick is 125 ms, just like the Rust TUI.
    const PERIOD: usize = 40;
    let mut sprites = Vec::new();
    let mut timeline = Vec::new();
    for tick in 0..PERIOD {
        let sprite = cat::portrait(100, Mood::Idle, tick as u64, false, 0);
        let idx = sprites
            .iter()
            .position(|s| s == &sprite)
            .unwrap_or_else(|| {
                sprites.push(sprite);
                sprites.len() - 1
            });
        timeline.push(idx);
    }
    doc.push_str("<style>@media (prefers-reduced-motion:no-preference){");
    for i in 1..sprites.len() {
        write!(
            doc,
            "#p{i}{{animation:p{i} 5s steps(1,end) infinite}}@keyframes p{i}{{"
        )
        .unwrap();
        for (k, &active) in timeline.iter().enumerate() {
            if k == 0 || (timeline[k - 1] == i) != (active == i) {
                write!(
                    doc,
                    "{}%{{opacity:{}}}",
                    k as f32 * 2.5,
                    usize::from(active == i)
                )
                .unwrap();
            }
        }
        doc.push_str("100%{opacity:0}}");
    }
    doc.push_str(
        "}</style><g shape-rendering='crispEdges'><g transform='translate(90 22) scale(4)'>",
    );
    // The full cat is always visible, including with reduced motion. Each
    // animated layer contains only the pixels that change from the base.
    let base = &sprites[0];
    doc.push_str(&svg::pixels(base));
    for (i, sprite) in sprites.iter().enumerate().skip(1) {
        writeln!(doc, "<g id='p{i}' opacity='0'>{}</g>", patch(base, sprite)).unwrap();
    }
    doc.push_str("</g>");
    write!(
        doc,
        "<g transform='translate(611 120) scale(14)'>{}</g>",
        svg::pixels(&brand::wordmark())
    )
    .unwrap();
    doc.push_str("<path fill='#79e4d4' d='M611 266h6v6h-6zM617 272h6v6h-6zM623 278h6v6h-6zM617 284h6v6h-6zM611 290h6v6h-6z'/></g><text x='651' y='290' font-family='DejaVu Sans Mono,monospace' font-size='27' fill='#dfe5f1'>Código y voz en tu terminal</text></svg>\n");
    doc
}
