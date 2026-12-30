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
}

fn _assert_send_sync() {
    fn _check<T: Send + Sync>() {}
    _check::<EditorModel>();
}
