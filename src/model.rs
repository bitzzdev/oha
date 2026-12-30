//! Editor model, configuration and action outcomes.

use crate::buffer::Buffer;
use std::path::PathBuf;

/// Kind of an interactive prompt shown at the bottom of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptKind {
    OpenFile,
    SaveAs,
    Find,
    GotoLine,
}

/// Editor interaction mode. All actions are invoked through shortcuts; there
/// is no colon command-line mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Normal,
    Insert,
    Visual,
}

/// An interactive prompt.
#[derive(Debug, Clone)]
pub struct Prompt {
    pub kind: PromptKind,
    pub input: String,
    /// Placeholder / hint shown to the user.
    pub hint: String,
}

/// Search results across the buffer.
#[derive(Debug, Clone, Default)]
pub struct SearchState {
    pub query: String,
    /// Matches as (row, char_col).
    pub matches: Vec<(usize, usize)>,
    pub current: usize,
}

/// Outcome returned by an action, interpreted by the editor component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionOutcome {
    None,
    Quit,
    OpenPrompt(PromptKind),
    ClosePrompt,
    SetStatus(String),
    SetDirty(bool),
}

/// Editor-specific configuration loaded from the config TOML file.
#[derive(Debug, Clone)]
pub struct EditorConfig {
    pub tab_width: usize,
    pub show_line_numbers: bool,
    pub mouse: bool,
    pub config_path: PathBuf,
}

impl Default for EditorConfig {
    fn default() -> Self {
        Self {
            tab_width: 4,
            show_line_numbers: true,
            mouse: true,
            config_path: default_config_path(),
        }
    }
}

fn default_config_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("oha")
        .join("oha.toml")
}

/// The full editable state of the editor.
#[derive(Debug, Clone)]
pub struct EditorModel {
    pub buffer: Buffer,
    pub config: EditorConfig,
    pub status: String,
    pub browser_open: bool,
    pub browser_selected: usize,
    pub browser_scroll: usize,
    pub browser_dir: String,
    pub browser_items: Vec<String>,
    pub input_mode: bool,
    pub prompt: Option<Prompt>,
    pub search: Option<SearchState>,
    pub pending_quit: bool,
    pub screen_rows: usize,
    pub screen_cols: usize,
    pub mode: Mode,
    pub undo_stack: Vec<Buffer>,
    pub redo_stack: Vec<Buffer>,
}

impl Default for EditorModel {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorModel {
    pub fn new() -> Self {
        Self {
            buffer: Buffer::new(),
            config: EditorConfig::default(),
            status: String::new(),
            browser_open: false,
            browser_selected: 0,
            browser_scroll: 0,
            browser_dir: String::new(),
            browser_items: Vec::new(),
            input_mode: false,
            prompt: None,
            search: None,
            pending_quit: false,
            screen_rows: 24,
            screen_cols: 80,
            mode: Mode::default(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn set_status(&mut self, message: impl Into<String>) {
        self.status = message.into();
    }

    pub fn current_file(&self) -> Option<&str> {
        self.buffer.filename.as_deref()
    }

    pub fn current_dir(&self) -> String {
        self.buffer
            .filename
            .as_deref()
            .and_then(|p| {
                std::path::Path::new(p)
                    .parent()
                    .map(|p| p.to_string_lossy().to_string())
            })
            .unwrap_or_else(|| {
                std::env::current_dir()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string()
            })
    }

    /// Save to the current filename, prompting save_as if none is set.
    pub fn save_file(&mut self) -> std::io::Result<bool> {
        // Returns true if saved to a (new) path.
        if self.buffer.filename.is_none() {
            return Ok(false);
        }
        self.buffer.save(None)?;
        Ok(true)
    }

    pub fn save_as(&mut self, path: &str) -> std::io::Result<()> {
        let p = std::path::Path::new(path);
        self.buffer.save(Some(p))?;
        Ok(())
    }

    pub fn open_file(&mut self, path: &str) -> std::io::Result<()> {
        let b = Buffer::load_file(std::path::Path::new(path))?;
        self.buffer = b;
        self.search = None;
        self.set_status(format!("opened {}", path));
        Ok(())
    }

    pub fn clear_buffer(&mut self) {
        self.buffer = Buffer::new();
        self.search = None;
        self.set_status("new buffer");
    }

    /// Rebuild search matches for the current query.
    pub fn run_search(&mut self) {
        let query = match self.search.as_ref() {
            Some(s) => s.query.clone(),
            None => return,
        };
        if query.is_empty() {
            self.search = None;
            return;
        }
        let mut matches = Vec::new();
        for (r, row) in self.buffer.rows.iter().enumerate() {
            let mut start = 0;
            while let Some(pos) = row.chars[start..].find(&query) {
                let abs = start + pos;
                matches.push((r, abs));
                start = abs + 1;
            }
        }
        if let Some(s) = self.search.as_mut() {
            s.matches = matches;
            s.current = 0;
        }
    }

    pub fn go_to_match(&mut self, idx: usize) -> bool {
        let (row, col) = {
            let Some(s) = self.search.as_mut() else {
                return false;
            };
            if s.matches.is_empty() {
                return false;
            }
            let idx = idx % s.matches.len();
            s.current = idx;
            s.matches[idx]
        };
        self.buffer.cursor_row = row;
        self.buffer.cursor_col = col;
        self.buffer.scroll_row = row.saturating_sub(self.screen_rows / 2);
        self.buffer.scroll_col = 0;
        true
    }

    pub fn buffer_is_dirty(&self) -> bool {
        self.buffer.dirty
    }
    /// Push the current buffer onto the undo stack and clear the redo stack.
    pub fn push_undo(&mut self) {
        if self.undo_stack.len() >= 500 {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.buffer.clone());
        self.redo_stack.clear();
    }

    /// Restore the last undo snapshot. Returns true if a snapshot was restored.
    pub fn undo(&mut self) -> bool {
        if let Some(snapshot) = self.undo_stack.pop() {
            self.redo_stack.push(self.buffer.clone());
            self.buffer = snapshot;
            self.set_status("undo");
            true
        } else {
            self.set_status("nothing to undo");
            false
        }
    }

    /// Restore the last redo snapshot. Returns true if a snapshot was restored.
    pub fn redo(&mut self) -> bool {
        if let Some(snapshot) = self.redo_stack.pop() {
            self.undo_stack.push(self.buffer.clone());
            self.buffer = snapshot;
            self.set_status("redo");
            true
        } else {
            self.set_status("nothing to redo");
            false
        }
    }

    /// Enter insert mode, saving an undo snapshot first.
    pub fn enter_insert(&mut self) {
        if self.mode != Mode::Insert {
            self.push_undo();
        }
        self.mode = Mode::Insert;
        self.set_status("-- INSERT --");
    }

    /// Enter normal mode.
    pub fn enter_normal(&mut self) {
        if self.mode != Mode::Normal {
            self.push_undo();
        }
        self.mode = Mode::Normal;
        self.set_status("-- NORMAL --");
    }

    /// Enter visual mode.
    pub fn enter_visual(&mut self) {
        if self.mode != Mode::Visual {
            self.push_undo();
        }
        self.mode = Mode::Visual;
        self.set_status("-- VISUAL --");
    }
}

fn _assert_send_sync() {
    fn _check<T: Send + Sync>() {}
    _check::<EditorModel>();
}
