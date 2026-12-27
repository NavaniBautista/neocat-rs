//! Local adaptation of Organic Driven Development, with optional planning by the local agent.
//! The same data produces the TUI, Markdown file and optional Engram copy.
use crate::{
    agent::Job,
    store::{Feature, Journal, clean, cut},
};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Task {
    pub title: String,
    pub check: String,
    pub proof: Option<usize>,
    pub first_evidence: usize,
}

pub const HELP: &str = "Inicia con /plan y tu objetivo. Después usa\n\n/odd tarea Saludo en español | cargo test saludo\n/evidencia Comprobé que la salida es Hola\n/odd verificar T1 E1\n/odd corregir T1 Saludo en náhuatl | cargo test saludo\n/odd exportar\n/odd engram\n/cerrar\n\nLos dos últimos destinos son opcionales y requieren tu autorización. El comando /odd muestra el documento activo.";

fn one_line(s: &str) -> String {
    clean(s).split_whitespace().collect::<Vec<_>>().join(" ")
}
fn numbered(text: &str, prefix: &str) -> Result<usize> {
    text.strip_prefix(prefix)
        .and_then(|n| n.parse::<usize>().ok())
        .filter(|n| *n > 0)
        .with_context(|| format!("Usa {prefix} seguido del número que aparece en /odd"))
}
impl Feature {
    fn slug(&self) -> String {
        let name = self
            .goal
            .to_ascii_lowercase()
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| !s.is_empty())
            .take(4)
            .collect::<Vec<_>>()
            .join("-");
        let name = if name.is_empty() {
            "objetivo"
        } else {
            cut(&name, 42)
        };
        format!("{name}-{}", self.started)
    }
    pub fn path(&self) -> String {
        format!("odd/tasks/{}.md", self.slug())
    }
    pub fn topic(&self) -> String {
        format!("odd/{}/tasks", self.slug())
    }
    pub fn document(&self) -> String {
        let mut out = format!(
            "# {}\n\nDocumento previsto en {}\n\n## Specs\n",
            one_line(&self.goal),
            self.path()
        );
        if self.tasks.is_empty() {
            writeln!(out, "\nS1 · {}", one_line(&self.goal)).unwrap();
        }
        for (i, t) in self.tasks.iter().enumerate() {
            writeln!(
                out,
                "\nS{} · {}\n\nComprobación prevista · {}",
                i + 1,
                t.title,
                t.check
            )
            .unwrap();
        }
        out.push_str("\n## Tasks\n\n");
        if self.tasks.is_empty() {
            out.push_str("Aún sin tareas. Agrega una con /odd tarea.\n");
        }
        for (i, t) in self.tasks.iter().enumerate() {
            let id = i + 1;
            let checked = if t.proof.is_some() { 'x' } else { ' ' };
            let state = t.proof.map_or("pendiente".to_owned(), |e| format!("E{e}"));
            writeln!(
                out,
                "- [{checked}] T{id} · S{id} · {} · Neo local · {state}",
                t.title
            )
            .unwrap();
        }
        out.push_str("\n## Log\n\nL1 · Petición original\n\n");
        for line in self.goal.split('\n') {
            writeln!(out, "    {line}").unwrap();
        }
        for (i, line) in self.log.iter().enumerate() {
            writeln!(out, "\nL{} · {line}", i + 2).unwrap();
        }
        for (i, line) in self.steps.iter().enumerate() {
            writeln!(out, "\nAvance {} · {}", i + 1, one_line(line)).unwrap();
        }
        for (i, line) in self.evidence.iter().enumerate() {
            writeln!(out, "\nE{} · Evidencia\n", i + 1).unwrap();
            for row in line.trim_end().split('\n') {
                writeln!(out, "    {row}").unwrap();
            }
        }
        out
    }
    fn define(&mut self, arg: &str, id: Option<usize>) -> Result<()> {
        let (title, check) = arg
            .split_once('|')
            .context("Escribe la tarea y su comprobación separadas por |")?;
        let title = one_line(title);
        let check = one_line(check);
        ensure!(
            !title.is_empty() && !check.is_empty() && arg.len() <= 3000,
            "Usa un título y una comprobación de hasta 3000 bytes en total"
        );
        let task = Task {
            title,
            check,
            proof: None,
            first_evidence: self.evidence.len() + 1,
        };
        if let Some(id) = id {
            let old = self.tasks.get_mut(id - 1).context("No existe esa tarea")?;
            self.log.push(format!(
                "Reabrí T{id}. Antes se pedía «{}» y se comprobaba con «{}».",
                old.title, old.check
            ));
            *old = task;
        } else {
            self.tasks.push(task);
        }
        Ok(())
    }
    fn verify(&mut self, text: &str) -> Result<()> {
        let (id, e) = text.split_once(' ').context("Usa /odd verificar T1 E1")?;
        let id = numbered(id, "T")?;
        let e = numbered(e.trim(), "E")?;
        let task = self.tasks.get_mut(id - 1).context("No existe esa tarea")?;
        ensure!(
            e >= task.first_evidence && e <= self.evidence.len(),
            "Usa una evidencia registrada después de definir o corregir la tarea."
        );
        task.proof = Some(e);
        self.log.push(format!("Vinculaste T{id} a E{e}."));
        Ok(())
    }
}

/// Preserve the original user goal. Tool output can only describe unfinished
/// tasks and intended checks, never approvals or evidence.
pub fn draft(goal: &str, tasks: &[String]) -> Result<Feature> {
    ensure!(
        (1..=8).contains(&tasks.len()) && tasks.iter().map(String::len).sum::<usize>() <= 6000,
        "Propón de 1 a 8 tareas breves con su comprobación."
    );
    let mut journal = Journal::default();
    journal.plan(goal)?;
    let mut feature = journal.feature.context("Falta el objetivo")?;
    for task in tasks {
        feature.define(task, None)?;
    }
    Ok(feature)
}

pub enum ResultView {
    Show(String),
    Save(String),
    Job(Job),
}
pub fn handle(j: &mut Journal, command: &str) -> Result<ResultView> {
    use ResultView::*;
    let line = command.trim();
    let (name, raw) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let arg = raw.trim();
    match name {
        "" => {
            return Ok(Show(
                j.feature
                    .as_ref()
                    .map(Feature::document)
                    .unwrap_or(HELP.into()),
            ));
        }
        "ayuda" => return Ok(Show(HELP.to_string())),
        "ultimo" => {
            return Ok(Show(
                j.finished
                    .last()
                    .context("No hay objetivos cerrados")?
                    .document(),
            ));
        }
        "exportar" if arg.is_empty() => return Ok(Job(crate::agent::Job::ExportOdd)),
        "engram" if arg.is_empty() => return Ok(Job(crate::agent::Job::MirrorOdd)),
        "iniciar" if !arg.is_empty() => {
            j.plan(arg)?;
        }
        "paso" | "evidencia" => j.progress(arg, name == "evidencia")?,
        "cerrar" if arg.is_empty() => {
            j.close()?;
            return Ok(Save("Objetivo archivado. Consulta /odd ultimo.".into()));
        }
        _ => {
            let f = j
                .feature
                .as_mut()
                .context("Inicia un objetivo con /plan o neo odd iniciar")?;
            match name {
                "tarea" => f.define(arg, None)?,
                "corregir" => {
                    let (id, t) = arg
                        .split_once(' ')
                        .context("Indica la tarea, el cambio y la comprobación")?;
                    f.define(t, Some(numbered(id, "T")?))?;
                }
                "verificar" => f.verify(arg)?,
                _ => bail!("Revisa las opciones con /odd ayuda"),
            }
        }
    }
    Ok(Save(j.feature.as_ref().unwrap().document()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn una_correccion_reabre_solo_su_tarea_y_no_recicla_evidencia() {
        let mut j = Journal::default();
        for op in [
            "iniciar Agrega un formato\ncon acentos",
            "tarea Entrada | Prueba de entrada",
            "tarea Salida | Inspección manual",
            "evidencia Se ven los acentos",
            "verificar T1 E1",
            "verificar T2 E1",
            "corregir T2 Salida en un archivo | Leer salida.txt",
        ] {
            handle(&mut j, op).unwrap();
        }
        assert!(j.close().is_err());
        assert!(handle(&mut j, "verificar T2 E1").is_err());
        let text = j.feature.as_ref().unwrap().document();
        assert!(text.contains("[x] T1") && text.contains("[ ] T2"));
        assert!(text.contains("Agrega un formato\n    con acentos"));
        handle(&mut j, "evidencia Leí el archivo").unwrap();
        handle(&mut j, "verificar T2 E2").unwrap();
        j.close().unwrap();
        assert!(j.finished[0].document().contains("L4 · Reabrí T2"));
    }
    #[test]
    fn rechaza_indices_y_tareas_incompletas() {
        let mut j = Journal::default();
        j.plan("prueba").unwrap();
        for op in [
            "tarea falta prueba",
            "tarea a | ",
            "verificar T0 E1",
            "verificar T1 E0",
            "corregir T99 a | b",
        ] {
            assert!(handle(&mut j, op).is_err());
        }
        assert!(j.feature.unwrap().tasks.is_empty());
    }
}
