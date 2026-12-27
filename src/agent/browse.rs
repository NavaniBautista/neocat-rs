//! A turn owns its cache and list of successfully consulted sources.
use super::{Config, Event, Internet, Mood, Project, Sink};
use crate::web::{Request, Response, supplied_by_user};
use anyhow::{Result, ensure};

#[derive(Default)]
pub(super) struct Browser<'a> {
    pub prompt: Option<&'a str>,
    pages: Vec<(String, String, String)>,
}

impl<'a> Browser<'a> {
    pub fn for_prompt(prompt: &'a str) -> Self {
        Self {
            prompt: Some(prompt),
            ..Self::default()
        }
    }

    pub async fn read(
        &mut self,
        c: &Config,
        p: &Project,
        input: &str,
        sink: &Sink,
    ) -> Result<String> {
        let mut req = Request::from_input(&c.web, input)?;
        if let Some((_, _, body)) = self
            .pages
            .iter()
            .find(|(original, source, _)| original == req.address() || source == req.address())
        {
            return Ok(body.clone());
        }
        let original = req.address().to_owned();
        let mut visited = Vec::new();
        let generated = self
            .prompt
            .is_some_and(|prompt| !supplied_by_user(input, prompt));
        loop {
            ensure!(
                visited.len() < 4 && !visited.iter().any(|url| url == req.address()),
                "Detuve una cadena de redirecciones de {}.",
                req.host()
            );
            visited.push(req.address().to_owned());
            if c.web.modo == Internet::Pregunta || generated {
                let reason = if generated {
                    "El modelo agregó datos a la consulta. "
                } else {
                    ""
                };
                sink.confirm(
                    "¿Consulto esta página?",
                    &format!("GET {}\n\n{reason}El sitio recibirá la ruta y los parámetros de esta dirección. Revisa que no haya datos privados.", req.address()),
                ).await?;
            }
            sink.state(Mood::Read, format!("Consultando {}", req.host()))?;
            match req.fetch(&c.web, &p.root).await? {
                Response::Redirect(next) => req = next,
                Response::Page(page) => {
                    sink.send(Event::Activity(format!("Web · {}", req.host())))?;
                    self.pages
                        .push((original, req.address().into(), page.clone()));
                    return Ok(page);
                }
            }
        }
    }

    pub fn cite(&self, mut text: String) -> String {
        let mut added = false;
        for (_, source, _) in &self.pages {
            if !text.contains(source) {
                if !added {
                    text.push_str("\n\nFuentes consultadas");
                    added = true;
                }
                text.push_str(&format!("\n{source}"));
            }
        }
        text
    }
}
