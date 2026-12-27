//! Project memory contains observed effects, never a model's claims.
//! Only these typed, bounded entries can enter the automatic Engram topic.
use crate::store::{Journal, clean, cut, seconds};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Action {
    Saved(String),
    Undone(String),
    Command { test: bool, code: Option<i32> },
    Reviewed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    time: u64,
    action: Action,
    share: bool,
}

impl Action {
    fn describe(&self) -> String {
        let name = |path: &str| {
            let path = clean(path);
            if crate::web::private_text(&path) || path.contains(['\n', '\t']) {
                "archivo privado".to_owned()
            } else {
                cut(&path, 220).to_owned()
            }
        };
        match self {
            Self::Saved(path) => format!("Guardé {}", name(path)),
            Self::Undone(path) => format!("Deshice el cambio en {}", name(path)),
            Self::Command { test, code } => {
                let command = if *test {
                    "cargo test --locked"
                } else {
                    "Comando autorizado"
                };
                match code {
                    Some(n) => format!("{command} · salida {n}"),
                    None => format!("{command} · interrumpido"),
                }
            }
            Self::Reviewed => "Guardian Angel aprobó el índice revisado".into(),
        }
    }
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Notebook {
    entries: Vec<Entry>,
    pub pending: bool,
}

impl Notebook {
    pub fn record(&mut self, action: Action, share: bool) {
        if self.entries.len() >= 12 {
            self.entries.drain(..=self.entries.len() - 12);
        }
        self.entries.push(Entry {
            time: seconds(),
            action,
            share,
        });
        self.pending = self.entries.iter().any(|entry| entry.share) && (self.pending || share);
    }

    fn render(&self, shared_only: bool) -> String {
        let now = seconds();
        self.entries
            .iter()
            .filter(|entry| !shared_only || entry.share)
            .map(|entry| {
                let time = if shared_only {
                    format!("Unix {}", entry.time)
                } else {
                    match now.saturating_sub(entry.time) {
                        0..60 => "Ahora".to_string(),
                        s @ 60..3600 => format!("Hace {} min", s / 60),
                        s @ 3600..86400 => format!("Hace {} h", s / 3600),
                        86400..172800 => "Hace 1 día".to_string(),
                        s => format!("Hace {} días", s / 86400),
                    }
                };
                format!("{time} · {}", entry.action.describe())
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn report(&self) -> String {
        self.render(false)
    }

    pub fn to_sync(&self) -> Option<String> {
        self.pending
            .then(|| self.render(true))
            .filter(|view| !view.is_empty())
    }
}

impl Journal {
    /// Recover a matching decision even if it is older than the most recent notes.
    pub fn related(&self, prompt: &str) -> Vec<&str> {
        let input = prompt.to_lowercase();
        let words: std::collections::BTreeSet<_> = input
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| word.chars().count() >= 4)
            .take(80)
            .collect();
        let mut notes: Vec<_> = self
            .notes
            .iter()
            .rev()
            .map(|note| {
                let haystack = note.to_lowercase();
                let score = words
                    .iter()
                    .filter(|term| haystack.contains(**term))
                    .count();
                (score, note.as_str())
            })
            .collect();
        notes.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        notes.into_iter().take(8).map(|(_, s)| s).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn solo_comparte_acciones_del_periodo_autorizado() {
        let mut n = Notebook::default();
        n.record(Action::Saved("local.txt".into()), false);
        assert!(n.to_sync().is_none());
        n.record(Action::Saved("compartido.txt".into()), true);
        let mirror = n.to_sync().unwrap();
        assert!(!mirror.contains("local.txt") && mirror.contains("compartido.txt"));
        for _ in 0..12 {
            n.record(Action::Reviewed, false);
        }
        assert_eq!(n.report().lines().count(), 12);
        assert!(n.to_sync().is_none());
    }
    #[test]
    fn prioriza_una_nota_antigua_si_responde_a_la_pregunta() {
        let mut journal = Journal::default();
        journal.remember("Teclado · usamos F9").unwrap();
        for i in 1..12 {
            journal.remember(&format!("Nota {i}")).unwrap();
        }
        let related = journal.related("¿Qué teclado usamos?");
        assert_eq!(related.len(), 8);
        assert!(related[0].contains("F9"));
        assert!(related[1].contains("11"));
    }
}
