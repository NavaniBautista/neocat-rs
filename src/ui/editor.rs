use crate::store::clean;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Debug, Default)]
pub struct Editor {
    pub text: String,
    pub cursor: usize,
    pub revision: u64,
    undo_dictation: Option<(String, usize, u64)>,
}
impl Editor {
    fn changed(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        self.undo_dictation = None;
    }
    pub fn set(&mut self, s: String) {
        self.changed();
        self.text = s;
        self.cursor = self.text.len();
    }
    pub fn take(&mut self) -> String {
        self.changed();
        self.cursor = 0;
        std::mem::take(&mut self.text)
    }
    pub fn insert(&mut self, s: &str) {
        let s = clean(&s.replace("\r\n", "\n").replace('\r', "\n")).replace('\t', "    ");
        if self.text.len() + s.len() > crate::model::MAX_REQUEST_BYTES || s.is_empty() {
            return;
        }
        self.changed();
        self.text.insert_str(self.cursor, &s);
        self.cursor += s.len();
    }
    pub fn dictate(&mut self, s: &str) -> bool {
        let (old, prev) = (self.text.clone(), self.cursor);
        let start = if self.cursor > 0 && !self.text[..self.cursor].ends_with(char::is_whitespace) {
            " "
        } else {
            ""
        };
        let end = if self.cursor < self.text.len()
            && !self.text[self.cursor..].starts_with(char::is_whitespace)
        {
            " "
        } else {
            ""
        };
        self.insert(&format!("{start}{}{end}", s.trim()));
        if old == self.text {
            return false;
        }
        self.undo_dictation = Some((old, prev, self.revision));
        true
    }
    pub fn undo_voice(&mut self) -> bool {
        if let Some((s, pos, stamp)) = self.undo_dictation.take()
            && self.revision == stamp
        {
            self.set(s);
            self.cursor = pos;
            return true;
        }
        false
    }
    pub fn left(&mut self) {
        self.cursor = self.text[..self.cursor]
            .grapheme_indices(true)
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0);
    }
    pub fn right(&mut self) {
        if let Some(g) = self.text[self.cursor..].graphemes(true).next() {
            self.cursor += g.len();
        }
    }
    pub fn backspace(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let b = self.cursor;
        self.left();
        self.text.drain(self.cursor..b);
        self.changed()
    }
    pub fn delete(&mut self) {
        if self.cursor == self.text.len() {
            return;
        }
        let start = self.cursor;
        self.right();
        self.text.drain(start..self.cursor);
        self.cursor = start;
        self.changed()
    }
    pub fn erase_word(&mut self) {
        let head = &self.text[..self.cursor];
        let i = head
            .trim_end()
            .split_word_bound_indices()
            .next_back()
            .map(|(i, _)| i)
            .unwrap_or(0);
        self.text.drain(i..self.cursor);
        self.cursor = i;
        self.changed();
    }
    pub fn home(&mut self) {
        self.cursor = self.text[..self.cursor]
            .rfind('\n')
            .map(|n| n + 1)
            .unwrap_or(0)
    }
    pub fn end(&mut self) {
        self.cursor = self.text[self.cursor..]
            .find('\n')
            .map(|n| self.cursor + n)
            .unwrap_or(self.text.len())
    }
    pub fn vertical(&mut self, down: bool) -> bool {
        let before = &self.text[..self.cursor];
        let line = before.rfind('\n').map(|i| i + 1).unwrap_or(0);
        let col = self.text[line..self.cursor].graphemes(true).count();
        let target = if down {
            if let Some(next) = self.text[self.cursor..].find('\n') {
                self.cursor + next + 1
            } else {
                return false;
            }
        } else if line > 0 {
            self.text[..line - 1]
                .rfind('\n')
                .map(|i| i + 1)
                .unwrap_or(0)
        } else {
            return false;
        };
        let s = self.text[target..].split('\n').next().unwrap_or("");
        self.cursor = target + s.graphemes(true).take(col).map(str::len).sum::<usize>();
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_y_voz() {
        let mut e = Editor::default();
        e.insert("¡sí!");
        e.left();
        e.dictate("aquí");
        assert_eq!(e.text, "¡sí aquí !");
        assert!(e.undo_voice());
        assert_eq!(e.text, "¡sí!");
        e.dictate("x");
        e.backspace();
        assert!(!e.undo_voice());
        e.set("a👩🏽‍💻e\u{301}".into());
        e.backspace();
        e.backspace();
        assert_eq!(e.text, "a");
        e.set("áé\njp".into());
        assert!(e.vertical(false));
        assert_eq!(e.cursor, 4);
        e.home();
        e.delete();
        assert_eq!(e.text, "é\njp");
    }
}
