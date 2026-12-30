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

    /// Word-character check for motions.
    fn is_word_char(c: char) -> bool {
        c.is_alphanumeric() || c == '_'
    }

    /// Move cursor to the start of the next word.
    pub fn move_word_next(&mut self) {
        self.clamp_cursor();
        let row_idx = self.cursor_row;
        let row_len = self.rows[row_idx].char_count();
        let mut col = self.cursor_col;
        let chars: Vec<char> = self.rows[row_idx].chars.chars().collect();

        // Skip word chars at/after current position (move past current word).
        while col < row_len && Self::is_word_char(chars[col]) {
            col += 1;
        }
        // Skip non-word chars to reach the start of the next word.
        while col < row_len && !Self::is_word_char(chars[col]) {
            col += 1;
        }

        if col >= row_len && self.cursor_row + 1 < self.rows.len() {
            self.cursor_row += 1;
            self.cursor_col = 0;
        } else {
            self.cursor_col = col.min(row_len);
        }
        self.clamp_cursor();
    }

    /// Move cursor to the start of the previous word.
    pub fn move_word_prev(&mut self) {
        self.clamp_cursor();
        if self.cursor_col == 0 && self.cursor_row == 0 {
            return;
        }
        let mut row = self.cursor_row;
        let mut col = self.cursor_col;

        if col == 0 {
            row = row.saturating_sub(1);
            col = self.rows[row].char_count();
        }

        let chars: Vec<char> = self.rows[row].chars.chars().collect();

        if col > 0 && Self::is_word_char(chars[col - 1]) {
            // Inside or at end of a word: skip word chars backwards.
            while col > 0 && Self::is_word_char(chars[col - 1]) {
                col -= 1;
            }
        } else {
            // At a non-word char: skip non-word chars, then word chars.
            while col > 0 && !Self::is_word_char(chars[col - 1]) {
                col -= 1;
            }
            while col > 0 && Self::is_word_char(chars[col - 1]) {
                col -= 1;
            }
        }

        self.cursor_row = row;
        self.cursor_col = col;
        self.clamp_cursor();
    }

    /// Move cursor to the end of the current word.
    pub fn move_word_end(&mut self) {
        self.clamp_cursor();
        let row_idx = self.cursor_row;
        let row_len = self.rows[row_idx].char_count();
        let mut col = self.cursor_col;
        let chars: Vec<char> = self.rows[row_idx].chars.chars().collect();

        while col < row_len && Self::is_word_char(chars[col]) {
            col += 1;
        }

        self.cursor_col = col.min(row_len);
        self.clamp_cursor();
    }

    /// Move cursor to the first line.
    pub fn move_doc_start(&mut self) {
        self.cursor_row = 0;
        self.cursor_col = 0;
        self.clamp_cursor();
    }

    /// Move cursor to the last line.
    pub fn move_doc_end(&mut self) {
        self.cursor_row = self.rows.len().saturating_sub(1);
        self.clamp_cursor();
    }

    /// Move cursor to the given 1-based line number.
    pub fn move_to_line(&mut self, line: usize) {
        self.cursor_row = line
            .saturating_sub(1)
            .min(self.rows.len().saturating_sub(1));
        self.cursor_col = 0;
        self.clamp_cursor();
    }

    /// Delete characters from `start` to `end` (end exclusive).
    /// Returns the deleted text.
    pub fn delete_range(&mut self, start: (usize, usize), end: (usize, usize)) -> String {
        let (start_row, start_col) = start;
        let (end_row, end_col) = end;

        if start_row > end_row || (start_row == end_row && start_col >= end_col) {
            return String::new();
        }

        if start_row == end_row {
            let row = self.rows.get_mut(start_row).unwrap();
            let start_byte = row.byte_offset(start_col);
            let end_byte = row.byte_offset(end_col);
            let deleted: String = row.chars[start_byte..end_byte].chars().collect();
            row.chars.drain(start_byte..end_byte);
            self.cursor_row = start_row;
            self.cursor_col = start_col;
            self.dirty = true;
            deleted
        } else {
            let first_row = self.rows.get(start_row).unwrap();
            let start_byte = first_row.byte_offset(start_col);
            let kept_start: String = first_row.chars[..start_byte].chars().collect();

            let last_row = self.rows.get(end_row).unwrap();
            let end_byte = last_row.byte_offset(end_col);
            let kept_end: String = last_row.chars[end_byte..].chars().collect();

            let mut deleted = String::new();
            deleted.push_str(&first_row.chars[start_byte..]);
            deleted.push('\n');
            for row in self.rows.iter().take(end_row).skip(start_row + 1) {
                deleted.push_str(&row.chars);
                deleted.push('\n');
            }
            deleted.push_str(&last_row.chars[..end_byte]);

            let new_row = Row::new(&format!("{}{}", kept_start, kept_end));
            self.rows[start_row] = new_row;
            self.rows.drain(start_row + 1..=end_row);

            self.cursor_row = start_row;
            self.cursor_col = kept_start.chars().count();
            self.dirty = true;
            deleted
        }
    }

    /// Yank (copy) a range without modifying the buffer.
    pub fn yank_range(&self, start: (usize, usize), end: (usize, usize)) -> String {
        let (start_row, start_col) = start;
        let (end_row, end_col) = end;

        if start_row > end_row || (start_row == end_row && start_col >= end_col) {
            return String::new();
        }

        if start_row == end_row {
            let row = self.rows.get(start_row).unwrap();
            let start_byte = row.byte_offset(start_col);
            let end_byte = row.byte_offset(end_col);
            return row.chars[start_byte..end_byte].chars().collect();
        }

        let mut result = String::new();
        let first_row = self.rows.get(start_row).unwrap();
        let start_byte = first_row.byte_offset(start_col);
        result.push_str(&first_row.chars[start_byte..]);
        result.push('\n');
        for row in self.rows.iter().take(end_row).skip(start_row + 1) {
            result.push_str(&row.chars);
            result.push('\n');
        }
        let last_row = self.rows.get(end_row).unwrap();
        let end_byte = last_row.byte_offset(end_col);
        result.push_str(&last_row.chars[..end_byte]);
        result
    }

    /// Delete the current line and return its text (with trailing newline).
    pub fn delete_line(&mut self) -> String {
        self.clamp_cursor();
        let row = self.cursor_row;
        let line_text = self.rows[row].chars.clone();

        self.rows.remove(row);
        if self.rows.is_empty() {
            self.rows.push(Row::new(""));
        }
        let last = self.rows.len().saturating_sub(1);
        if row >= self.rows.len() {
            self.cursor_row = last;
        }
        self.cursor_col = if row == self.cursor_row {
            self.rows[self.cursor_row].char_count()
        } else {
            0
        };
        self.dirty = true;
        line_text
    }

    /// Yank (copy) the current line (with trailing newline).
    pub fn yank_line(&self) -> String {
        self.rows
            .get(self.cursor_row)
            .map(|r| format!("{}\n", r.chars))
            .unwrap_or_default()
    }

    /// Put (paste) text at the cursor.
    /// If `after` is true, insert after the cursor; otherwise before.
    /// If `text` ends with '\n', the put is line-wise (inserts new line(s)).
    pub fn put(&mut self, text: &str, after: bool) {
        if text.is_empty() {
            return;
        }
        self.clamp_cursor();

        let line_wise = text.ends_with('\n');
        let text = text.trim_end_matches('\n');

        if line_wise && !text.is_empty() {
            let rows: Vec<&str> = text.split('\n').collect();
            let insert_at = if after {
                self.cursor_row + 1
            } else {
                self.cursor_row
            };
            let mut offset = 0usize;
            for r in rows {
                if !r.is_empty() {
                    self.rows.insert(insert_at + offset, Row::new(r));
                    offset += 1;
                }
            }
            if after {
                self.cursor_row = insert_at + offset.saturating_sub(1);
            } else {
                self.cursor_row = insert_at;
            }
            self.cursor_col = 0;
        } else if !text.is_empty() {
            let col = if after {
                self.cursor_col + 1
            } else {
                self.cursor_col
            };
            let row_idx = self.cursor_row;
            let byte = self.rows[row_idx].byte_offset(col);
            self.rows[row_idx].chars.insert_str(byte, text);
            self.cursor_col = col + text.chars().count();
        }

        self.dirty = true;
        self.clamp_cursor();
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

    #[test]
    fn move_word_next_basic() {
        let mut b = Buffer::new();
        for c in "hello world".chars() {
            b.insert_char(c);
        }
        b.cursor_col = 0;
        b.move_word_next();
        assert_eq!(b.cursor_col, 6);
        assert_eq!(b.cursor_row, 0);
    }

    #[test]
    fn move_word_next_wraps_to_next_line() {
        let mut b = Buffer::new();
        for c in "hi".chars() {
            b.insert_char(c);
        }
        b.insert_newline();
        for c in "word".chars() {
            b.insert_char(c);
        }
        b.cursor_row = 0;
        b.cursor_col = 2;
        b.move_word_next();
        assert_eq!(b.cursor_row, 1);
        assert_eq!(b.cursor_col, 0);
    }

    #[test]
    fn move_word_prev_basic() {
        let mut b = Buffer::new();
        for c in "hello world".chars() {
            b.insert_char(c);
        }
        b.cursor_col = 11;
        b.move_word_prev();
        assert_eq!(b.cursor_col, 6);
    }

    #[test]
    fn move_word_prev_from_space() {
        let mut b = Buffer::new();
        for c in "hello world".chars() {
            b.insert_char(c);
        }
        b.cursor_col = 5;
        b.move_word_prev();
        assert_eq!(b.cursor_col, 0);
    }

    #[test]
    fn move_word_end_basic() {
        let mut b = Buffer::new();
        for c in "hello world".chars() {
            b.insert_char(c);
        }
        b.cursor_col = 0;
        b.move_word_end();
        assert_eq!(b.cursor_col, 5);
    }

    #[test]
    fn move_doc_start_and_end() {
        let mut b = Buffer::new();
        b.insert_char('a');
        b.insert_newline();
        b.insert_char('b');
        b.insert_newline();
        b.insert_char('c');
        b.cursor_row = 2;
        b.move_doc_start();
        assert_eq!(b.cursor_row, 0);
        assert_eq!(b.cursor_col, 0);
        b.move_doc_end();
        assert_eq!(b.cursor_row, 2);
    }

    #[test]
    fn move_to_line_works() {
        let mut b = Buffer::new();
        b.insert_char('a');
        b.insert_newline();
        b.insert_char('b');
        b.insert_newline();
        b.insert_char('c');
        b.move_to_line(3);
        assert_eq!(b.cursor_row, 2);
        b.move_to_line(10);
        assert_eq!(b.cursor_row, 2);
    }

    #[test]
    fn delete_range_single_line() {
        let mut b = Buffer::new();
        for c in "hello world".chars() {
            b.insert_char(c);
        }
        let deleted = b.delete_range((0, 0), (0, 5));
        assert_eq!(deleted, "hello");
        assert_eq!(b.current_row().chars, " world");
        assert_eq!(b.cursor_col, 0);
    }

    #[test]
    fn delete_range_multi_line() {
        let mut b = Buffer::new();
        b.insert_char('a');
        b.insert_char('b');
        b.insert_char('c');
        b.insert_newline();
        b.insert_char('d');
        b.insert_char('e');
        b.insert_char('f');
        let deleted = b.delete_range((0, 1), (1, 2));
        assert_eq!(deleted, "bc\nde");
        assert_eq!(b.row_count(), 1);
        assert_eq!(b.current_row().chars, "af");
    }

    #[test]
    fn yank_range_single_line() {
        let mut b = Buffer::new();
        for c in "hello world".chars() {
            b.insert_char(c);
        }
        let yanked = b.yank_range((0, 0), (0, 5));
        assert_eq!(yanked, "hello");
        assert_eq!(b.current_row().chars, "hello world");
    }

    #[test]
    fn yank_range_multi_line() {
        let mut b = Buffer::new();
        b.insert_char('a');
        b.insert_char('b');
        b.insert_newline();
        b.insert_char('c');
        b.insert_char('d');
        let yanked = b.yank_range((0, 1), (1, 1));
        assert_eq!(yanked, "b\nc");
    }

    #[test]
    fn delete_and_yank_line() {
        let mut b = Buffer::new();
        for c in "hi".chars() {
            b.insert_char(c);
        }
        b.insert_newline();
        for c in "there".chars() {
            b.insert_char(c);
        }
        b.cursor_row = 1;
        let yanked = b.yank_line();
        assert_eq!(yanked, "there\n");
        let deleted = b.delete_line();
        assert_eq!(deleted, "there");
        assert_eq!(b.row_count(), 1);
    }

    #[test]
    fn put_char_wise() {
        let mut b = Buffer::new();
        for c in "hello".chars() {
            b.insert_char(c);
        }
        b.cursor_col = 2;
        b.put("XY", false);
        assert_eq!(b.current_row().chars, "heXYllo");
        assert_eq!(b.cursor_col, 4);
    }

    #[test]
    fn put_after_cursor() {
        let mut b = Buffer::new();
        for c in "hello".chars() {
            b.insert_char(c);
        }
        b.cursor_col = 2;
        b.put("XY", true);
        assert_eq!(b.current_row().chars, "helXYlo");
        assert_eq!(b.cursor_col, 5);
    }

    #[test]
    fn put_line_wise() {
        let mut b = Buffer::new();
        for c in "first".chars() {
            b.insert_char(c);
        }
        b.insert_newline();
        for c in "third".chars() {
            b.insert_char(c);
        }
        b.cursor_row = 0;
        b.put("second\n", true);
        assert_eq!(b.row_count(), 3);
        assert_eq!(b.rows[1].chars, "second");
    }

    #[test]
    fn delete_range_empty_returns_empty() {
        let mut b = Buffer::new();
        b.insert_char('a');
        let deleted = b.delete_range((0, 0), (0, 0));
        assert_eq!(deleted, "");
    }
}
