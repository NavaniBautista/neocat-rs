use neocat_rs::{
    agent::Mood,
    ui::{cat, svg},
};
use std::{fmt::Write, fs};
fn main() -> std::io::Result<()> {
    use Mood::*;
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
        writeln!(grid,"<g transform='translate({x} {y})'><g transform='translate(27 24) scale(6)' shape-rendering='crispEdges'>{}</g><text x='150' y='277' font-family='monospace' font-size='18' font-weight='bold' fill='#fff2d9' text-anchor='middle'>{}</text></g>",svg::pixels(&cat::draw(*m,0,true)),m.name()).unwrap();
    }
    grid.push_str("</svg>");
    fs::write("target/gestos.svg", grid)?;
    use neocat_rs::{
        agent::Permission,
        config::Config,
        store::{Journal, Project},
        ui::{
            app::{App, Kind, Overlay},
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
    for (w, h) in [(120, 34), (104, 28), (80, 24), (66, 22), (42, 20), (28, 12)] {
        let frame = view(&app, w, h, false);
        fs::write(
            format!("target/home-{w}.svg"),
            svg::terminal(&frame, "NeoCat"),
        )?;
    }
    app.mood = Mood::Ask;
    app.add(Kind::User, "Cambia el saludo de Sol a Luna.");
    app.add(Kind::Tool, "leer · saludo.txt");
    app.message = "Esperando tu decisión".into();
    let (reply, _) = tokio::sync::oneshot::channel();
    app.panel = Some(Overlay::Consent(Permission {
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
    app.panel = None;
    app.mood = Mood::Happy;
    app.message = "Turno terminado".into();
    app.add(Kind::Tool, "Guardado · saludo.txt");
    app.add(
        Kind::Cat,
        "Listo. Cambié el saludo en saludo.txt.\n\n+Buenas noches, Luna.",
    );
    for (w, h) in [(112, 30), (80, 24), (36, 16)] {
        let f = view(&app, w, h, false);
        fs::write(
            format!("target/chat-{w}.svg"),
            svg::terminal(&f, "Neo terminó una edición"),
        )?;
    }
    Ok(())
}
