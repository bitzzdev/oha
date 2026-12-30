//! Configurable keybinds.
//!
//! A keymap maps a normalized key (code + modifiers) to an action name. Keys
//! are loaded from a TOML config file and can be customized without
//! recompiling.

use quickshelf::event::{KeyEventCode, KeyModifiers};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Deserialize)]
pub struct BindEntry {
    pub key: String,
    pub action: String,
}

/// A collection of key -> action bindings, keyed by a canonical key string.
#[derive(Debug, Clone, Default)]
pub struct Keymap {
    pub binds: HashMap<String, String>,
}

impl Keymap {
    /// Load bindings from a TOML file. Returns defaults if the file is absent
    /// or unreadable.
    pub fn load(path: &Path) -> Self {
        let mut km = Keymap::default();
        if let Ok(content) = std::fs::read_to_string(path) {
            if let Ok(cfg) = toml::from_str::<KeymapFile>(&content) {
                for entry in cfg.bind {
                    if let Some(code) = parse_key(&entry.key) {
                        let modifiers = modifiers_from_string(&entry.key);
                        let kb = Self::serialize_key(code, modifiers);
                        km.binds.insert(kb, entry.action);
                    }
                }
            }
        }
        if km.binds.is_empty() {
            km = Self::defaults();
        }
        km
    }

    /// Build the canonical string for a key (e.g. "ctrl-s").
    fn serialize_key(code: KeyEventCode, modifiers: KeyModifiers) -> String {
        let mut parts: Vec<String> = Vec::new();
        if modifiers.ctrl {
            parts.push("ctrl".to_string());
        }
        if modifiers.alt {
            parts.push("alt".to_string());
        }
        if modifiers.shift {
            parts.push("shift".to_string());
        }
        if modifiers.super_key {
            parts.push("super".to_string());
        }
        parts.push(code_to_string(code));
        parts.join("-")
    }

    /// Resolve a key to its bound action name, if any.
    pub fn resolve(&self, code: KeyEventCode, modifiers: KeyModifiers) -> Option<&str> {
        self.binds
            .get(&Self::serialize_key(code, modifiers))
            .map(|s| s.as_str())
    }

    fn defaults() -> Self {
        let mut binds = HashMap::new();
        let mut add = |key: &str, action: &str| {
            if let Some(code) = parse_key(key) {
                let modifiers = modifiers_from_string(key);
                binds.insert(Self::serialize_key(code, modifiers), action.to_string());
            }
        };
        // File / editor control.
        add("ctrl-s", "save");
        add("ctrl-q", "quit");
        add("ctrl-o", "open");
        add("ctrl-e", "toggle_browser");
        add("ctrl-i", "toggle_input_mode");
        add("ctrl-f", "find");
        add("ctrl-g", "goto_line");
        add("ctrl-w", "save_as");
        add("ctrl-n", "new_file");
        // Navigation.
        add("left", "move_left");
        add("right", "move_right");
        add("up", "move_up");
        add("down", "move_down");
        add("home", "move_home");
        add("end", "move_end");
        add("pageup", "scroll_up");
        add("pagedown", "scroll_down");
        add("ctrl-left", "move_word_left");
        add("ctrl-right", "move_word_right");
        // Editing.
        add("backspace", "delete_backward");
        add("delete", "delete_forward");
        add("enter", "insert_newline");
        add("tab", "insert_tab");
        add("ctrl-h", "delete_backward");

        // Modal editing (Neovim-style shortcuts, no colon commands).
        add("i", "enter_insert");
        add("v", "enter_visual");
        add("d", "delete_op");
        add("y", "yank_op");
        add("c", "change_op");
        add("x", "delete_char");
        add("p", "put_after");
        add("P", "put_before");
        add("u", "undo");
        add("ctrl-r", "redo");

        Keymap { binds }
    }
}

#[derive(Debug, Deserialize)]
struct KeymapFile {
    bind: Vec<BindEntry>,
}

/// Parse a key string like "ctrl-s", "alt-f1", "enter", "a", "1".
pub fn parse_key(s: &str) -> Option<KeyEventCode> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let key = s.split('-').next_back().unwrap_or("");
    parse_code(key)
}
fn modifiers_from_string(s: &str) -> KeyModifiers {
    let mut m = KeyModifiers::none();
    for part in s.split('-') {
        match part {
            "ctrl" => m.ctrl = true,
            "alt" => m.alt = true,
            "shift" => m.shift = true,
            "super" => m.super_key = true,
            _ => {}
        }
    }
    m
}

fn code_to_string(code: KeyEventCode) -> String {
    match code {
        KeyEventCode::Enter => "enter".into(),
        KeyEventCode::Tab => "tab".into(),
        KeyEventCode::Backspace => "backspace".into(),
        KeyEventCode::BackTab => "backtab".into(),
        KeyEventCode::Delete => "delete".into(),
        KeyEventCode::Left => "left".into(),
        KeyEventCode::Right => "right".into(),
        KeyEventCode::Up => "up".into(),
        KeyEventCode::Down => "down".into(),
        KeyEventCode::Home => "home".into(),
        KeyEventCode::End => "end".into(),
        KeyEventCode::PageUp => "pageup".into(),
        KeyEventCode::PageDown => "pagedown".into(),
        KeyEventCode::Esc => "esc".into(),
        KeyEventCode::Insert => "insert".into(),
        KeyEventCode::Null => "null".into(),
        KeyEventCode::Char(c) => c.to_string(),
        KeyEventCode::F(n) => format!("f{n}"),
        KeyEventCode::Other => "other".into(),
    }
}

fn parse_code(s: &str) -> Option<KeyEventCode> {
    let s = s.to_lowercase();
    match s.as_str() {
        "enter" => Some(KeyEventCode::Enter),
        "return" => Some(KeyEventCode::Enter),
        "tab" => Some(KeyEventCode::Tab),
        "backspace" => Some(KeyEventCode::Backspace),
        "delete" => Some(KeyEventCode::Delete),
        "left" => Some(KeyEventCode::Left),
        "right" => Some(KeyEventCode::Right),
        "up" => Some(KeyEventCode::Up),
        "down" => Some(KeyEventCode::Down),
        "home" => Some(KeyEventCode::Home),
        "end" => Some(KeyEventCode::End),
        "pageup" => Some(KeyEventCode::PageUp),
        "pagedown" => Some(KeyEventCode::PageDown),
        "esc" | "escape" => Some(KeyEventCode::Esc),
        "space" => Some(KeyEventCode::Char(' ')),
        "ins" | "insert" => Some(KeyEventCode::Insert),
        "nul" | "null" => Some(KeyEventCode::Null),
        s if s.len() == 1 => Some(KeyEventCode::Char(s.chars().next()?)),
        s if s.starts_with("f") => {
            let n: u16 = s[1..].parse().ok()?;
            Some(KeyEventCode::F(n.try_into().unwrap_or(1)))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quickshelf::event::KeyModifiers;

    #[test]
    fn parse_modifiers() {
        let modifiers = modifiers_from_string("ctrl-s");
        assert!(modifiers.ctrl);
        assert!(!modifiers.shift);
        let code = parse_key("ctrl-s").unwrap();
        assert_eq!(code, KeyEventCode::Char('s'));
        let modifiers = modifiers_from_string("ctrl-shift-f1");
        assert!(modifiers.ctrl && modifiers.shift);
        let code = parse_key("ctrl-shift-f1").unwrap();
        assert_eq!(code, KeyEventCode::F(1));
        let code = parse_key("enter").unwrap();
        assert_eq!(code, KeyEventCode::Enter);
        assert_eq!(parse_key("not-a-key"), None);
    }

    #[test]
    fn defaults_bind_save() {
        let km = Keymap::defaults();
        assert_eq!(
            km.resolve(
                KeyEventCode::Char('s'),
                KeyModifiers {
                    ctrl: true,
                    ..KeyModifiers::none()
                }
            ),
            Some("save")
        );
        assert_eq!(
            km.resolve(
                KeyEventCode::Char('q'),
                KeyModifiers {
                    ctrl: true,
                    ..KeyModifiers::none()
                }
            ),
            Some("quit")
        );
    }
}
