//! Action registry: built-in editor commands plus user-configurable external commands ("custom functions") that can be bound to a key.
use crate::model::{ActionOutcome, EditorModel, PromptKind};
use std::collections::HashMap;
use std::process::{Command, Stdio};

pub type ActionFn = Box<dyn Fn(&mut EditorModel, Option<&str>) -> ActionOutcome + Send + Sync>;

/// An external command bound to an `exec:` action.
#[derive(Debug, Clone)]
pub struct ExecCommand {
    pub command: String,
    pub args: Vec<String>,
}

pub struct Actions {
    commands: HashMap<String, ActionFn>,
    execs: HashMap<String, ExecCommand>,
}

impl Default for Actions {
    fn default() -> Self {
        Self::new()
    }
}

impl Actions {
    pub fn new() -> Self {
        let mut commands: HashMap<String, ActionFn> = HashMap::new();

        macro_rules! reg {
            ($name:expr, $f:expr) => {
                commands.insert($name.to_string(), Box::new($f));
            };
        }

        // File operations.
        reg!("save", |model, _| {
            if model.buffer.filename.is_none() {
                return ActionOutcome::OpenPrompt(PromptKind::SaveAs);
            }
            match model.save_file() {
                Ok(_) => {
                    model.set_status("saved");
                    ActionOutcome::None
                }
                Err(e) => ActionOutcome::SetStatus(format!("save failed: {e}")),
            }
        });
        reg!("save_as", |_model, _| {
            ActionOutcome::OpenPrompt(PromptKind::SaveAs)
        });
        reg!("new_file", |model, _| {
            if model.buffer_is_dirty() {
                model.set_status("unsaved changes; press ctrl-n again to discard");
                model.pending_quit = true;
                return ActionOutcome::None;
            }
            model.pending_quit = false;
            model.clear_buffer();
            ActionOutcome::None
        });
        reg!("open", |_model, _| {
            ActionOutcome::OpenPrompt(PromptKind::OpenFile)
        });
        reg!("quit", |model, _| {
            if model.buffer_is_dirty() && !model.pending_quit {
                model.pending_quit = true;
                model.set_status("unsaved changes; press ctrl-q again to quit");
                return ActionOutcome::None;
            }
            model.pending_quit = false;
            ActionOutcome::Quit
        });

        // View.
        reg!("toggle_browser", |model, _| {
            model.browser_open = !model.browser_open;
            model.set_status(if model.browser_open {
                "file browser open"
            } else {
                "file browser closed"
            });
            ActionOutcome::None
        });
        reg!("toggle_input_mode", |model, _| {
            model.input_mode = !model.input_mode;
            model.set_status(if model.input_mode {
                "input mode on"
            } else {
                "input mode off"
            });
            ActionOutcome::None
        });

        // Search / navigation.
        reg!("find", |_model, _| {
            ActionOutcome::OpenPrompt(PromptKind::Find)
        });
        reg!("find_next", |model, _| {
            let (idx, total) = match model.search.as_mut() {
                Some(s) if !s.matches.is_empty() => {
                    let idx = (s.current + 1) % s.matches.len();
                    (idx, s.matches.len())
                }
                _ => {
                    model.set_status("no active search");
                    return ActionOutcome::None;
                }
            };
            model.go_to_match(idx);
            model.set_status(format!("match {} of {}", idx + 1, total));
            ActionOutcome::None
        });
        reg!("find_prev", |model, _| {
            let (idx, total) = match model.search.as_mut() {
                Some(s) if !s.matches.is_empty() => {
                    let idx = (s.current + s.matches.len() - 1) % s.matches.len();
                    (idx, s.matches.len())
                }
                _ => {
                    model.set_status("no active search");
                    return ActionOutcome::None;
                }
            };
            model.go_to_match(idx);
            model.set_status(format!("match {} of {}", idx + 1, total));
            ActionOutcome::None
        });
        reg!("goto_line", |_model, _| {
            ActionOutcome::OpenPrompt(PromptKind::GotoLine)
        });

        // Cursor movement.
        reg!("move_left", |model, _| {
            model.buffer.move_left();
            ActionOutcome::None
        });
        reg!("move_right", |model, _| {
            model.buffer.move_right();
            ActionOutcome::None
        });
        reg!("move_up", |model, _| {
            model.buffer.move_up();
            ActionOutcome::None
        });
        reg!("move_down", |model, _| {
            model.buffer.move_down();
            ActionOutcome::None
        });
        reg!("move_home", |model, _| {
            model.buffer.move_home();
            ActionOutcome::None
        });
        reg!("move_end", |model, _| {
            model.buffer.move_end();
            ActionOutcome::None
        });
        reg!("move_word_left", |model, _| {
            move_to_word_boundary(&mut model.buffer, false);
            ActionOutcome::None
        });
        reg!("move_word_right", |model, _| {
            move_to_word_boundary(&mut model.buffer, true);
            ActionOutcome::None
        });
        reg!("scroll_up", |model, _| {
            let step = model.screen_rows.max(1) / 2;
            model.buffer.scroll_row = model.buffer.scroll_row.saturating_sub(step);
            ActionOutcome::None
        });
        reg!("scroll_down", |model, _| {
            let step = model.screen_rows.max(1) / 2;
            model.buffer.scroll_row = model.buffer.scroll_row.saturating_add(step);
            ActionOutcome::None
        });

        // Editing.
        reg!("delete_backward", |model, _| {
            model.buffer.delete_backward();
            ActionOutcome::None
        });
        reg!("delete_forward", |model, _| {
            model.buffer.delete_forward();
            ActionOutcome::None
        });
        reg!("insert_newline", |model, _| {
            model.buffer.insert_newline();
            ActionOutcome::None
        });
        reg!("insert_tab", |model, _| {
            model.buffer.insert_tab(model.config.tab_width);
            ActionOutcome::None
        });
        reg!("insert_char", |model, ch| {
            if let Some(c) = ch {
                if let Some(ch_) = c.chars().next() {
                    model.buffer.insert_char(ch_);
                }
            }
            ActionOutcome::None
        });

        // Modal editing.
        reg!("enter_insert", |model, _| {
            model.enter_insert();
            ActionOutcome::None
        });
        reg!("enter_visual", |model, _| {
            model.enter_visual();
            ActionOutcome::None
        });
        reg!("delete_op", |_model, _| { ActionOutcome::None });
        reg!("yank_op", |_model, _| { ActionOutcome::None });
        reg!("change_op", |_model, _| { ActionOutcome::None });
        reg!("delete_char", |_model, _| { ActionOutcome::None });
        reg!("put_after", |_model, _| { ActionOutcome::None });
        reg!("put_before", |_model, _| { ActionOutcome::None });
        reg!("undo", |_model, _| { ActionOutcome::None });
        reg!("redo", |_model, _| { ActionOutcome::None });

        Self {
            commands,
            execs: HashMap::new(),
        }
    }

    /// Register a named action (a "custom function") callable from a keybind.
    pub fn register(&mut self, name: &str, f: ActionFn) {
        self.commands.insert(name.to_string(), f);
    }

    /// Register an external command exposed as `exec:<name>`.
    pub fn register_exec(&mut self, name: &str, cmd: ExecCommand) {
        self.execs.insert(name.to_string(), cmd);
    }

    /// Dispatch a bound action. `ch` is the typed character for `insert_char`.
    pub fn dispatch(&self, model: &mut EditorModel, name: &str, ch: Option<&str>) -> ActionOutcome {
        if let Some(rest) = name.strip_prefix("exec:") {
            return match self.execs.get(rest) {
                Some(cmd) => run_exec(model, cmd),
                None => ActionOutcome::SetStatus(format!("unknown command: {rest}")),
            };
        }
        let ch = ch.and_then(|s| s.chars().next());
        self.commands
            .get(name)
            .map(|f| f(model, ch.map(|c| c.to_string()).as_deref()))
            .unwrap_or(ActionOutcome::None)
    }
}

/// Substitute `%f` (file), `%d` (directory), `%n` (file name) and run.
fn run_exec(model: &mut EditorModel, cmd: &ExecCommand) -> ActionOutcome {
    let file = model.current_file().unwrap_or("");
    let name = std::path::Path::new(file)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let dir = model.current_dir();
    let substitute = |s: &str| {
        s.replace("%f", file)
            .replace("%d", &dir)
            .replace("%n", &name)
    };
    let mut command = Command::new(substitute(&cmd.command));
    for arg in &cmd.args {
        command.arg(substitute(arg));
    }
    command.stdin(Stdio::null());
    command.stdout(Stdio::null());
    command.stderr(Stdio::null());
    match command.spawn() {
        Ok(_child) => ActionOutcome::SetStatus(format!("executed {}", cmd.command)),
        Err(e) => ActionOutcome::SetStatus(format!("exec failed: {e}")),
    }
}

fn move_to_word_boundary(buffer: &mut crate::buffer::Buffer, forward: bool) {
    let row_idx = buffer.cursor_row;
    let row_len = buffer.rows[row_idx].chars.chars().count();
    let mut col = buffer.cursor_col;
    let chars: Vec<char> = buffer.rows[row_idx].chars.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    if forward {
        if col >= row_len {
            return;
        }
        // skip non-word
        while col < row_len && !is_word(chars[col]) {
            col += 1;
        }
        // skip word
        while col < row_len && is_word(chars[col]) {
            col += 1;
        }
        buffer.cursor_col = col.min(row_len);
    } else {
        if col == 0 {
            return;
        }
        let mut c = col;
        while c > 0 && !is_word(chars[c - 1]) {
            c -= 1;
        }
        while c > 0 && is_word(chars[c - 1]) {
            c -= 1;
        }
        buffer.cursor_col = c;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dispatch_unknown_is_none() {
        let mut model = EditorModel::new();
        let actions = Actions::new();
        assert!(matches!(
            actions.dispatch(&mut model, "no_such_action", None),
            ActionOutcome::None
        ));
    }

    #[test]
    fn quit_without_dirty_quits() {
        let mut model = EditorModel::new();
        let actions = Actions::new();
        assert!(matches!(
            actions.dispatch(&mut model, "quit", None),
            ActionOutcome::Quit
        ));
    }
}
