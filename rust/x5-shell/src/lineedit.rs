//! Small interactive line editor and command history for x5sh.
//!
//! The shell puts the controlling PTY into non-canonical/no-echo mode while
//! reading a command line, so arrow keys, Home/End, Ctrl-A/E/U/K/W and
//! Up/Down history recall work without any external readline library.

pub const MAX_HISTORY: usize = 200;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Editor {
    chars: Vec<char>,
    cursor: usize,
}

impl Editor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn text(&self) -> String {
        self.chars.iter().collect()
    }

    pub fn len(&self) -> usize {
        self.chars.len()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn set(&mut self, text: &str) {
        self.chars = text.chars().collect();
        self.cursor = self.chars.len();
    }

    pub fn insert_char(&mut self, c: char) {
        let pos = self.cursor.min(self.chars.len());
        self.chars.insert(pos, c);
        self.cursor = pos + 1;
    }

    pub fn insert_str(&mut self, s: &str) {
        for c in s.chars() {
            self.insert_char(c);
        }
    }

    /// Remove the character before the cursor. Returns true if changed.
    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.chars.remove(self.cursor);
        true
    }

    /// Delete the character under the cursor. Returns true if changed.
    pub fn delete(&mut self) -> bool {
        if self.cursor >= self.chars.len() {
            return false;
        }
        self.chars.remove(self.cursor);
        true
    }

    pub fn move_left(&mut self) -> bool {
        if self.cursor > 0 {
            self.cursor -= 1;
            true
        } else {
            false
        }
    }

    pub fn move_right(&mut self) -> bool {
        if self.cursor < self.chars.len() {
            self.cursor += 1;
            true
        } else {
            false
        }
    }

    pub fn home(&mut self) -> bool {
        if self.cursor != 0 {
            self.cursor = 0;
            true
        } else {
            false
        }
    }

    pub fn end(&mut self) -> bool {
        if self.cursor != self.chars.len() {
            self.cursor = self.chars.len();
            true
        } else {
            false
        }
    }

    /// Move to the start of the previous word (Alt-b / Ctrl-Left).
    pub fn word_left(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let mut i = self.cursor;
        while i > 0 && self.chars[i - 1].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !self.chars[i - 1].is_whitespace() {
            i -= 1;
        }
        if i == self.cursor {
            false
        } else {
            self.cursor = i;
            true
        }
    }

    /// Move to the end of the next word (Alt-f / Ctrl-Right).
    pub fn word_right(&mut self) -> bool {
        let len = self.chars.len();
        if self.cursor >= len {
            return false;
        }
        let mut i = self.cursor;
        while i < len && !self.chars[i].is_whitespace() {
            i += 1;
        }
        while i < len && self.chars[i].is_whitespace() {
            i += 1;
        }
        if i == self.cursor {
            false
        } else {
            self.cursor = i;
            true
        }
    }

    /// Alt-d: kill from the cursor to the end of the current/next word.
    pub fn kill_word_forward(&mut self) -> bool {
        let len = self.chars.len();
        if self.cursor >= len {
            return false;
        }
        let mut i = self.cursor;
        while i < len && !self.chars[i].is_whitespace() {
            i += 1;
        }
        if i == self.cursor {
            while i < len && self.chars[i].is_whitespace() {
                i += 1;
            }
            while i < len && !self.chars[i].is_whitespace() {
                i += 1;
            }
        }
        if i == self.cursor {
            return false;
        }
        self.chars.drain(self.cursor..i);
        true
    }

    /// Ctrl-K: kill from the cursor to the end of the line.
    pub fn kill_to_end(&mut self) -> bool {
        if self.cursor < self.chars.len() {
            self.chars.truncate(self.cursor);
            true
        } else {
            false
        }
    }

    /// Ctrl-U: kill from the start of the line to the cursor.
    pub fn kill_to_start(&mut self) -> bool {
        if self.cursor > 0 {
            self.chars.drain(0..self.cursor);
            self.cursor = 0;
            true
        } else {
            false
        }
    }

    /// Ctrl-W: kill the previous shell word (whitespace + non-whitespace).
    pub fn kill_word(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let mut start = self.cursor;
        while start > 0 && self.chars[start - 1].is_whitespace() {
            start -= 1;
        }
        while start > 0 && !self.chars[start - 1].is_whitespace() {
            start -= 1;
        }
        if start == self.cursor {
            return false;
        }
        self.chars.drain(start..self.cursor);
        self.cursor = start;
        true
    }
}

#[derive(Debug, Default, Clone)]
pub struct History {
    entries: Vec<String>,
    index: Option<usize>,
    draft: String,
}

impl History {
    pub fn from_lines<I, S>(lines: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut entries: Vec<String> = Vec::new();
        for line in lines {
            let s = line.into();
            if !s.is_empty() {
                entries.push(s);
            }
        }
        if entries.len() > MAX_HISTORY {
            let drop = entries.len() - MAX_HISTORY;
            entries.drain(0..drop);
        }
        Self {
            entries,
            index: None,
            draft: String::new(),
        }
    }

    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    pub fn reset_nav(&mut self) {
        self.index = None;
        self.draft.clear();
    }

    pub fn push(&mut self, line: &str) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return;
        }
        self.entries.push(trimmed.to_string());
        if self.entries.len() > MAX_HISTORY {
            self.entries.remove(0);
        }
        self.reset_nav();
    }

    /// Move to the previous (older) history entry, first saving `current` as
    /// the draft restored when moving past the newest entry.
    pub fn prev(&mut self, current: &str) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }
        let idx = match self.index {
            None => {
                self.draft = current.to_string();
                self.entries.len() - 1
            }
            Some(i) => {
                if i == 0 {
                    return None;
                }
                i - 1
            }
        };
        self.index = Some(idx);
        Some(self.entries[idx].clone())
    }

    /// Move to the next (newer) history entry, returning the saved draft after
    /// the newest entry.
    pub fn next(&mut self) -> Option<String> {
        let idx = self.index?;
        if idx + 1 < self.entries.len() {
            self.index = Some(idx + 1);
            Some(self.entries[idx + 1].clone())
        } else {
            self.index = None;
            Some(std::mem::take(&mut self.draft))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editing_basics() {
        let mut e = Editor::new();
        e.insert_str("echo hi");
        assert_eq!(e.text(), "echo hi");
        e.move_left();
        e.move_left();
        e.insert_char('X');
        assert_eq!(e.text(), "echo Xhi");
        assert!(e.backspace());
        assert_eq!(e.text(), "echo hi");
        assert!(e.delete());
        assert_eq!(e.text(), "echo i");
        e.home();
        assert_eq!(e.cursor(), 0);
        e.end();
        assert_eq!(e.cursor(), e.len());
        assert!(!e.delete());
        assert!(e.backspace());
        assert_eq!(e.text(), "echo ");
    }

    #[test]
    fn kill_operations() {
        let mut e = Editor::new();
        e.set("one two three");
        e.kill_word();
        assert_eq!(e.text(), "one two ");
        e.kill_to_start();
        assert_eq!(e.text(), "");
        e.set("abcdef");
        e.move_left();
        e.move_left();
        e.kill_to_end();
        assert_eq!(e.text(), "abcd");
    }

    #[test]
    fn word_movement_and_kill_forward() {
        let mut e = Editor::new();
        e.set("one two three");
        assert!(e.word_left());
        assert_eq!(e.cursor(), 8);
        assert!(e.word_left());
        assert_eq!(e.cursor(), 4);
        assert!(e.word_right());
        assert_eq!(e.cursor(), 8);
        e.home();
        assert!(e.kill_word_forward());
        assert_eq!(e.text(), " two three");
        e.home();
        assert!(e.kill_word_forward());
        assert_eq!(e.text(), " three");
    }

    #[test]
    fn history_recall_and_draft() {
        let mut h = History::from_lines(["first", "second", "", "third"]);
        assert_eq!(h.entries(), &["first", "second", "third"]);
        assert_eq!(h.prev("current draft").as_deref(), Some("third"));
        assert_eq!(h.prev("").as_deref(), Some("second"));
        assert_eq!(h.prev("").as_deref(), Some("first"));
        assert_eq!(h.prev(""), None);
        assert_eq!(h.next().as_deref(), Some("second"));
        assert_eq!(h.next().as_deref(), Some("third"));
        assert_eq!(h.next().as_deref(), Some("current draft"));
        assert_eq!(h.next(), None);
    }

    #[test]
    fn history_cap_and_push() {
        let lines: Vec<String> = (0..250).map(|i| format!("cmd{i}")).collect();
        let mut h = History::from_lines(lines);
        assert_eq!(h.entries().len(), MAX_HISTORY);
        assert_eq!(h.entries().first().unwrap(), "cmd50");
        h.push("next");
        assert_eq!(h.entries().last().unwrap(), "next");
        assert_eq!(h.entries().len(), MAX_HISTORY);
        h.push("   ");
        assert_eq!(h.entries().last().unwrap(), "next");
    }
}
