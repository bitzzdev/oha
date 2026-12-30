//! Text buffer: rows of text, cursor, dirty tracking, load/save.

use std::path::Path;

/// Highlight category assigned to a single character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Highlight {
    #[default]
    Normal,
    Comment,
    String_,
    Number,
    Keyword,
    Match,
}

#[derive(Debug, Clone, Default)]
pub struct Row {
    pub chars: String,
}

impl Row {
    pub fn new(s: &str) -> Self {
        Self {
            chars: s.to_string(),
        }
    }

    pub fn char_count(&self) -> usize {
        self.chars.chars().count()
    }

    /// Byte offset of the `char_index`-th character.
    pub fn byte_offset(&self, char_index: usize) -> usize {
        self.chars
            .char_indices()
            .nth(char_index)
            .map(|(b, _)| b)
            .unwrap_or(self.chars.len())
    }
}

/// The editable text buffer.
#[derive(Debug, Clone)]
pub struct Buffer {
    pub rows: Vec<Row>,
    pub cursor_row: usize,
    pub cursor_col: usize, // char index within row
    pub dirty: bool,
    pub filename: Option<String>,
    pub scroll_row: usize,
    pub scroll_col: usize, // char index
}

impl Default for Buffer {
    fn default() -> Self {
        Self::new()
    }
}

impl Buffer {
    pub fn new() -> Self {
        Self {
            rows: vec![Row::new("")],
            cursor_row: 0,
            cursor_col: 0,
            dirty: false,
            filename: None,
            scroll_row: 0,
            scroll_col: 0,
        }
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn row(&self, idx: usize) -> Option<&Row> {
        self.rows.get(idx)
    }

    pub fn row_mut(&mut self, idx: usize) -> Option<&mut Row> {
        self.rows.get_mut(idx)
    }

    /// Clamp the cursor into valid range.
    pub fn clamp_cursor(&mut self) {
        if self.cursor_row >= self.rows.len() {
            self.cursor_row = self.rows.len().saturating_sub(1);
        }
        let max_col = self.rows[self.cursor_row].char_count();
        self.cursor_col = self.cursor_col.min(max_col);
    }

    pub fn current_row_mut(&mut self) -> &mut Row {
        self.clamp_cursor();
        self.rows.get_mut(self.cursor_row).unwrap()
    }

    pub fn current_row(&self) -> &Row {
        &self.rows[self.cursor_row]
    }

    /// Insert a character at the cursor.
    pub fn insert_char(&mut self, ch: char) {
        self.clamp_cursor();
        let col = self.cursor_col;
        let row = self.current_row_mut();
        let byte = row.byte_offset(col);
        row.chars.insert(byte, ch);
        self.cursor_col += 1;
        self.dirty = true;
    }

    /// Insert a tab as spaces.
    pub fn insert_tab(&mut self, width: usize) {
        for _ in 0..width {
            self.insert_char(' ');
        }
    }

    /// Insert a newline, splitting the current row at the cursor.
    pub fn insert_newline(&mut self) {
        self.clamp_cursor();
        let col = self.cursor_col;
        let row = std::mem::take(&mut self.rows[self.cursor_row]);
        // split_at splits on byte boundary; col is a char index, convert.
        let byte = row.byte_offset(col);
        let (left, right) = row.chars.split_at(byte);
        let left_row = Row::new(left);
        let right_row = Row::new(right);
        self.rows[self.cursor_row] = left_row;
        self.rows.insert(self.cursor_row + 1, right_row);
        self.cursor_row += 1;
        self.cursor_col = 0;
        self.dirty = true;
    }

    /// Delete the character before the cursor (backspace).
    pub fn delete_backward(&mut self) {
        self.clamp_cursor();
        if self.cursor_col == 0 {
            if self.cursor_row == 0 {
                return;
            }
            // Merge with previous row.
            let col = self.rows[self.cursor_row - 1].char_count();
            let cur = self.rows.remove(self.cursor_row);
            let prev = &mut self.rows[self.cursor_row - 1];
            prev.chars.push_str(&cur.chars);
            self.cursor_row -= 1;
            self.cursor_col = col;
            self.dirty = true;
        } else {
            let col = self.cursor_col;
            let row = self.current_row_mut();
            let byte = row.byte_offset(col);
            // find start of the char before cursor
            let start = row.chars[..byte]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            row.chars.drain(start..byte);
            self.cursor_col -= 1;
            self.dirty = true;
        }
    }

    /// Delete the character after the cursor (delete).
    pub fn delete_forward(&mut self) {
        self.clamp_cursor();
        let row = self.current_row();
        if self.cursor_col >= row.char_count() {
            // merge with next row
            if self.cursor_row + 1 < self.rows.len() {
                let next = self.rows.remove(self.cursor_row + 1);
                let cur = self.current_row_mut();
                cur.chars.push_str(&next.chars);
                self.dirty = true;
            }
            return;
        }
        let col = self.cursor_col;
        let row = self.current_row_mut();
        let byte = row.byte_offset(col);
        let end = row.chars[byte..]
            .char_indices()
            .next()
            .map(|(i, _)| byte + i)
            .unwrap_or(row.chars.len());
        row.chars.drain(byte..end);
        self.dirty = true;
    }

    pub fn move_left(&mut self) {
        self.clamp_cursor();
        if self.cursor_col > 0 {
            self.cursor_col -= 1;
        } else if self.cursor_row > 0 {
            self.cursor_row -= 1;
            self.cursor_col = self.rows[self.cursor_row].char_count();
        }
    }

    pub fn move_right(&mut self) {
        self.clamp_cursor();
        let row = &self.rows[self.cursor_row];
        if self.cursor_col < row.char_count() {
            self.cursor_col += 1;
        } else if self.cursor_row + 1 < self.rows.len() {
            self.cursor_row += 1;
            self.cursor_col = 0;
        }
    }

    pub fn move_up(&mut self) {
        if self.cursor_row > 0 {
            self.cursor_row -= 1;
        }
        self.clamp_cursor();
    }

    pub fn move_down(&mut self) {
        if self.cursor_row + 1 < self.rows.len() {
            self.cursor_row += 1;
        }
        self.clamp_cursor();
    }

    pub fn move_home(&mut self) {
        self.cursor_col = 0;
    }

    pub fn move_end(&mut self) {
        self.cursor_col = self.rows[self.cursor_row].char_count();
    }

    /// Load a file into the buffer.
    pub fn load_file(path: &Path) -> std::io::Result<Self> {
        let content = std::fs::read_to_string(path)?;
        let rows: Vec<Row> = if content.is_empty() {
            vec![Row::new("")]
        } else {
            // Preserve a trailing empty row if the file ends with '\n'.
            let ends_nl = content.ends_with('\n');
            let mut lines: Vec<Row> = content.lines().map(Row::new).collect();
            if ends_nl {
                lines.push(Row::new(""));
            }
            lines
        };
        Ok(Self {
            rows,
            cursor_row: 0,
            cursor_col: 0,
            dirty: false,
            filename: Some(path.to_string_lossy().to_string()),
            scroll_row: 0,
            scroll_col: 0,
        })
    }

    /// Save the buffer to its filename (or the given path).
    pub fn save(&mut self, path: Option<&Path>) -> std::io::Result<()> {
        let target = path.or_else(|| self.filename.as_deref().map(Path::new));
        let target = target
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidInput, "no filename"))?;
        let mut out = String::new();
        for (i, row) in self.rows.iter().enumerate() {
            if i > 0 {
                out.push('\n');
            }
            out.push_str(&row.chars);
        }
        // If the buffer ends with an empty row (trailing newline), add it.
        if self.rows.last().map(|r| r.is_empty()).unwrap_or(false) && !out.ends_with('\n') {
            out.push('\n');
        }
        std::fs::write(target, out)?;
        if let Some(p) = path {
            self.filename = Some(p.to_string_lossy().to_string());
        }
        self.dirty = false;
        Ok(())
    }

    pub fn set_dirty(&mut self, value: bool) {
        self.dirty = value;
    }
}

impl Row {
    pub fn is_empty(&self) -> bool {
        self.chars.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_delete() {
        let mut b = Buffer::new();
        b.insert_char('a');
        b.insert_char('b');
        assert_eq!(b.current_row().chars, "ab");
        b.insert_newline();
        assert_eq!(b.row_count(), 2);
        assert_eq!(b.current_row().chars, "");
        b.delete_backward();
        assert_eq!(b.row_count(), 1);
        assert_eq!(b.current_row().chars, "ab");
    }

    #[test]
    fn load_roundtrip() {
        let mut b = Buffer::load_file(Path::new("test.txt")).unwrap();
        assert!(!b.rows.is_empty());
        let tmp = std::env::temp_dir().join("oha-buffer-test.txt");
        b.save(Some(&tmp)).unwrap();
        let loaded = Buffer::load_file(&tmp).unwrap();
        let a: String = b
            .rows
            .iter()
            .map(|r| r.chars.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let c: String = loaded
            .rows
            .iter()
            .map(|r| r.chars.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        assert_eq!(a, c);
        let _ = std::fs::remove_file(tmp);
    }
}
