//! The editor component: buffer rendering, file browser, status bar,
//! keybind dispatch and mouse handling.

use quickshelf::component::{Component, ComponentId, EventOutcome};
use quickshelf::event::{Event, KeyEventCode, MouseButton, MouseCodeEvent};
use quickshelf::layout::{Alignment, Rect};
use quickshelf::state::AppState;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;

use crate::actions::Actions;
use crate::buffer::Highlight;
use crate::keymap::Keymap;
use crate::model::{ActionOutcome, EditorModel, PromptKind};
use crate::syntax::{classify_path, highlight_line};

const BROWSER_WIDTH: u16 = 30;
const LINE_NUMBER_WIDTH: u16 = 6;
const STATUS_HEIGHT: u16 = 1;

/// Pending operator waiting for a motion or repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PendingOp {
    Delete,
    Yank,
    Change,
}

/// Visual selection mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VisualMode {
    Char,
}

pub struct Editor {
    model: EditorModel,
    keymap: Keymap,
    actions: Actions,
    pending_op: Option<PendingOp>,
    visual_start: Option<(usize, usize)>,
    visual_mode: VisualMode,
    register: String,
}

impl Editor {
    pub fn new() -> Self {
        Self {
            model: EditorModel::new(),
            keymap: Keymap::load(&EditorModel::default().config.config_path),
            actions: Actions::new(),
            pending_op: None,
            visual_start: None,
            visual_mode: VisualMode::Char,
            register: String::new(),
        }
    }

    fn apply_outcome(&mut self, outcome: ActionOutcome, state: &mut AppState) {
        match outcome {
            ActionOutcome::Quit => {
                state.running = false;
            }
            ActionOutcome::OpenPrompt(kind) => {
                let (hint, input) = match kind {
                    PromptKind::OpenFile => ("Open".to_string(), String::new()),
                    PromptKind::SaveAs => (
                        "Save as".to_string(),
                        self.model.current_file().unwrap_or("").to_string(),
                    ),
                    PromptKind::Find => (
                        "Find".to_string(),
                        self.model
                            .search
                            .as_ref()
                            .map(|s| s.query.clone())
                            .unwrap_or_default(),
                    ),
                    PromptKind::GotoLine => ("Goto line".to_string(), String::new()),
                };
                self.model.prompt = Some(crate::model::Prompt { kind, input, hint });
            }
            ActionOutcome::ClosePrompt => {
                self.model.prompt = None;
            }
            ActionOutcome::SetStatus(message) => {
                self.model.set_status(message);
            }
            ActionOutcome::SetDirty(value) => {
                self.model.buffer.dirty = value;
            }
            ActionOutcome::None => {}
        }
    }

    fn confirm_prompt(&mut self) {
        let Some(prompt) = self.model.prompt.take() else {
            return;
        };
        match prompt.kind {
            PromptKind::OpenFile => {
                if !prompt.input.is_empty() {
                    if let Err(e) = self.model.open_file(&prompt.input) {
                        self.model.set_status(format!("open failed: {e}"));
                    } else {
                        self.model.browser_open = false;
                    }
                }
            }
            PromptKind::SaveAs => {
                if !prompt.input.is_empty() {
                    if let Err(e) = self.model.save_as(&prompt.input) {
                        self.model.set_status(format!("save failed: {e}"));
                    } else {
                        self.model.set_status("saved");
                    }
                }
            }
            PromptKind::Find => {
                let query = prompt.input.clone();
                self.model.search = Some(crate::model::SearchState {
                    query,
                    ..Default::default()
                });
                self.model.run_search();
                if self
                    .model
                    .search
                    .as_ref()
                    .map(|s| !s.matches.is_empty())
                    .unwrap_or(false)
                {
                    self.model.go_to_match(0);
                }
                self.model.set_status(format!("find: {}", prompt.input));
            }
            PromptKind::GotoLine => {
                if let Ok(line) = prompt.input.trim().parse::<usize>() {
                    let row = line
                        .saturating_sub(1)
                        .min(self.model.buffer.row_count().saturating_sub(1));
                    self.model.buffer.cursor_row = row;
                    self.model.buffer.cursor_col = 0;
                    self.model.buffer.scroll_row = row.saturating_sub(self.model.screen_rows / 2);
                }
            }
        }
    }

    fn refresh_browser(&mut self) {
        let dir = self.model.current_dir();
        self.model.browser_dir = dir.clone();
        let mut items: Vec<String> = Vec::new();
        items.push("[d] ..".to_string());
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let mut list: Vec<_> = entries.filter_map(|e| e.ok()).collect();
            list.sort_by_key(|e| {
                (
                    !e.file_type().map(|ft| ft.is_dir()).unwrap_or(false),
                    e.file_name().clone(),
                )
            });
            for e in list {
                let name = e.file_name().to_string_lossy().to_string();
                let is_dir = e.file_type().map(|ft| ft.is_dir()).unwrap_or(false);
                items.push(format!("{} {}", if is_dir { "[d]" } else { "[f]" }, name));
            }
        }
        self.model.browser_items = items;
        self.model.browser_selected = self
            .model
            .browser_selected
            .min(self.model.browser_items.len().saturating_sub(1));
    }

    fn handle_browser_key(&mut self, key: &KeyEventCode) -> Option<EventOutcome> {
        match key {
            KeyEventCode::Up | KeyEventCode::Char('k') => {
                if self.model.browser_selected > 0 {
                    self.model.browser_selected -= 1;
                }
                self.model.browser_scroll = self.model.browser_selected;
            }
            KeyEventCode::Down | KeyEventCode::Char('j') => {
                let last = self.model.browser_items.len().saturating_sub(1);
                if self.model.browser_selected < last {
                    self.model.browser_selected += 1;
                }
                self.model.browser_scroll = self.model.browser_selected;
            }
            KeyEventCode::Enter => {
                self.open_browser_selected();
            }
            KeyEventCode::Esc | KeyEventCode::Char('q') => {
                self.model.browser_open = false;
                self.model.set_status("file browser closed");
            }
            _ => return None,
        }
        Some(EventOutcome::Consumed)
    }

    fn open_browser_selected(&mut self) {
        let idx = self.model.browser_selected;
        let entry = self.model.browser_items.get(idx).map(|s| s.as_str());
        let Some(entry) = entry else { return };
        if entry == "[d] .." {
            if let Some(parent) = std::path::Path::new(&self.model.current_dir()).parent() {
                self.model.browser_dir = parent.to_string_lossy().to_string();
                self.refresh_browser();
            }
            return;
        }
        let (_, name) = entry.split_once(' ').unwrap_or(("", entry));
        let path = std::path::Path::new(&self.model.current_dir()).join(name);
        if path.is_dir() {
            self.model.browser_dir = path.to_string_lossy().to_string();
            self.refresh_browser();
        } else if let Err(e) = self.model.open_file(&path.to_string_lossy()) {
            self.model.set_status(format!("open failed: {e}"));
        } else {
            self.model.browser_open = false;
        }
    }

    fn handle_prompt_key(&mut self, key: &KeyEventCode) -> EventOutcome {
        match key {
            KeyEventCode::Esc => {
                self.model.prompt = None;
            }
            KeyEventCode::Enter => {
                self.confirm_prompt();
            }
            KeyEventCode::Backspace => {
                if let Some(p) = &mut self.model.prompt {
                    p.input.pop();
                }
            }
            KeyEventCode::Char(c) => {
                if let Some(p) = &mut self.model.prompt {
                    p.input.push(*c);
                }
            }
            _ => {}
        }
        EventOutcome::Consumed
    }

    fn handle_mouse(&mut self, m: &MouseCodeEvent) -> EventOutcome {
        match m {
            MouseCodeEvent::Press {
                button,
                column,
                row,
            } => {
                if *button != MouseButton::Left {
                    return EventOutcome::Ignored;
                }
                let col = *column as usize;
                let row = *row as usize;
                let height = self.model.screen_rows;
                let browser_open = self.model.browser_open;
                let browser_width = if browser_open {
                    BROWSER_WIDTH as usize
                } else {
                    0
                };
                if browser_open
                    && col < browser_width
                    && row < height.saturating_sub(STATUS_HEIGHT as usize)
                {
                    let idx = self.model.browser_scroll + row;
                    if idx < self.model.browser_items.len() {
                        self.model.browser_selected = idx;
                        self.open_browser_selected();
                    }
                    return EventOutcome::Consumed;
                }
                if col >= browser_width && row < height.saturating_sub(STATUS_HEIGHT as usize) {
                    let editor_x = browser_width;
                    let ln = if self.model.config.show_line_numbers {
                        LINE_NUMBER_WIDTH as usize
                    } else {
                        0
                    };
                    if col >= editor_x + ln {
                        let target_row = self.model.buffer.scroll_row + row;
                        let target_col = self.model.buffer.scroll_col + (col - editor_x - ln);
                        if target_row < self.model.buffer.row_count() {
                            self.model.buffer.cursor_row = target_row;
                            self.model.buffer.cursor_col =
                                target_col.min(self.model.buffer.rows[target_row].char_count());
                        }
                    }
                }
                EventOutcome::Consumed
            }
            MouseCodeEvent::WheelUp { .. } => {
                if self.model.browser_open {
                    self.model.browser_selected = self.model.browser_selected.saturating_sub(1);
                } else {
                    let step = self.model.screen_rows.max(1) / 2;
                    self.model.buffer.scroll_row =
                        self.model.buffer.scroll_row.saturating_sub(step);
                }
                EventOutcome::Consumed
            }
            MouseCodeEvent::WheelDown { .. } => {
                if self.model.browser_open {
                    let last = self.model.browser_items.len().saturating_sub(1);
                    self.model.browser_selected = (self.model.browser_selected + 1).min(last);
                } else {
                    let step = self.model.screen_rows.max(1) / 2;
                    self.model.buffer.scroll_row =
                        self.model.buffer.scroll_row.saturating_add(step);
                }
                EventOutcome::Consumed
            }
            _ => EventOutcome::Ignored,
        }
    }

    /// Clamp scroll offsets so the cursor stays on screen. Call after edits or
    /// cursor movement.
    fn ensure_cursor_visible(&mut self) {
        let buffer = &self.model.buffer;
        let text_width = self
            .model
            .screen_cols
            .saturating_sub(BROWSER_WIDTH as usize)
            .saturating_sub(if self.model.config.show_line_numbers {
                LINE_NUMBER_WIDTH as usize
            } else {
                0
            });
        let visible = self
            .model
            .screen_rows
            .saturating_sub(STATUS_HEIGHT as usize);

        let mut new_scroll_col = buffer.scroll_col;
        if buffer.cursor_col >= new_scroll_col + text_width {
            new_scroll_col = buffer.cursor_col.saturating_sub(text_width) + 1;
        }
        if buffer.cursor_col < new_scroll_col {
            new_scroll_col = buffer.cursor_col;
        }

        let mut new_scroll_row = buffer.scroll_row;
        if buffer.cursor_row >= new_scroll_row + visible {
            new_scroll_row = buffer.cursor_row.saturating_sub(visible) + 1;
        }
        if buffer.cursor_row < new_scroll_row {
            new_scroll_row = buffer.cursor_row;
        }

        self.model.buffer.scroll_col = new_scroll_col;
        self.model.buffer.scroll_row = new_scroll_row;
    }

    fn render_buffer(&self, frame: &mut Frame, area: Rect) {
        if area.height == 0 || area.width == 0 {
            return;
        }
        let kind = classify_path(self.model.current_file().unwrap_or(""));
        let visible_height = area.height as usize;
        let start_row = self.model.buffer.scroll_row;
        let end_row = (start_row + visible_height).min(self.model.buffer.row_count());
        let scroll_col = self.model.buffer.scroll_col;
        let show_ln = self.model.config.show_line_numbers;
        let ln_width = if show_ln {
            LINE_NUMBER_WIDTH as usize
        } else {
            0
        };
        let text_width = (area.width as usize).saturating_sub(ln_width);

        let cursor_row = self.model.buffer.cursor_row;
        let mut lines = Vec::with_capacity(visible_height);
        for (r, row) in self.model.buffer.rows[start_row..end_row]
            .iter()
            .enumerate()
        {
            let actual_r = start_row + r;
            let hl = highlight_line(&row.chars, kind);
            let chars: Vec<char> = row.chars.chars().collect();
            let mut spans: Vec<Span> = Vec::new();
            let mut i = scroll_col;
            let mut col = 0;
            while col < text_width && i < chars.len() {
                let h = hl.get(i).copied().unwrap_or(Highlight::Normal);
                let mut j = i;
                while j < chars.len() {
                    let hj = hl.get(j).copied().unwrap_or(Highlight::Normal);
                    if hj != h {
                        break;
                    }
                    if col >= text_width {
                        break;
                    }
                    col += 1;
                    j += 1;
                }
                let text: String = chars[i..j].iter().collect();
                spans.push(Span::styled(text, Style::default().fg(h.color())));
                i = j;
            }
            if spans.is_empty() {
                spans.push(Span::styled(
                    " ",
                    Style::default().fg(Highlight::Normal.color()),
                ));
            }
            let mut line_spans: Vec<Span> = Vec::new();
            if show_ln {
                let num = format!("{:>6} ", actual_r + 1);
                let style = if actual_r == cursor_row {
                    Style::default()
                        .fg(Color::Rgb(111, 166, 225))
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Rgb(90, 100, 110))
                };
                line_spans.push(Span::styled(num, style));
            }
            line_spans.extend(spans);
            lines.push(Line::from(line_spans));
        }
        while lines.len() < visible_height {
            lines.push(Line::from(""));
        }
        let para = Paragraph::new(Text::from(lines));
        frame.render_widget(para, area);
    }

    fn render_browser(&self, frame: &mut Frame, area: Rect) {
        let visible = area.height as usize;
        let items = &self.model.browser_items;
        if items.is_empty() {
            return;
        }
        let start = self.model.browser_scroll.min(items.len().saturating_sub(1));
        let end = (start + visible).min(items.len());
        let selected = self
            .model
            .browser_selected
            .min(items.len().saturating_sub(1));
        let mut lines = Vec::new();
        for (r, entry) in items[start..end].iter().enumerate() {
            let style = if r == selected {
                Style::default()
                    .bg(Color::Rgb(35, 134, 54))
                    .fg(Color::Rgb(201, 209, 217))
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            lines.push(Line::from(Span::styled(
                format!(
                    "{:<width$}",
                    entry,
                    width = (area.width as usize).saturating_sub(1)
                ),
                style,
            )));
        }
        while lines.len() < visible {
            lines.push(Line::from(""));
        }
        let block = Block::default()
            .borders(Borders::RIGHT)
            .title(" file browser ");
        let para = Paragraph::new(Text::from(lines)).block(block);
        frame.render_widget(para, area);
    }

    fn render_status(&self, frame: &mut Frame, area: Rect) {
        let fname = self.model.current_file().unwrap_or("[No Name]");
        let dirty = if self.model.buffer_is_dirty() {
            " [+]"
        } else {
            " "
        };
        let mode = match self.model.mode {
            crate::model::Mode::Normal => " NORMAL",
            crate::model::Mode::Insert => " INSERT",
            crate::model::Mode::Visual => " VISUAL",
        };
        let r = self.model.buffer.cursor_row + 1;
        let c = self.model.buffer.cursor_col + 1;
        let search_info = match &self.model.search {
            Some(s) if !s.matches.is_empty() => {
                format!(" [{}/{}] \"{}\"", s.current + 1, s.matches.len(), s.query)
            }
            _ => String::new(),
        };
        let left = format!("{}{}{}  {}:{}{}", fname, dirty, mode, r, c, search_info);
        let hints = " Ctrl-S save  Ctrl-Q quit  Ctrl-E browser  Ctrl-F find  Ctrl-G goto";
        let width = area.width as usize;
        let mut line = left;
        let pad = width.saturating_sub(line.len());
        let hint_start = pad.saturating_sub(hints.len());
        line.push_str(&" ".repeat(hint_start.min(pad)));
        if line.len() < width {
            let hint_part = &hints[..hints.len().min(width - line.len())];
            line.push_str(hint_part);
        }
        line.truncate(width);
        let para = Paragraph::new(line)
            .block(Block::default().borders(Borders::TOP))
            .alignment(Alignment::Left);
        frame.render_widget(para, area);
    }

    fn render_prompt(&self, frame: &mut Frame, area: Rect) {
        let Some(prompt) = &self.model.prompt else {
            return;
        };
        let height = 3u16;
        let y = area.height.saturating_sub(height);
        let rect = Rect {
            x: 0,
            y,
            width: area.width,
            height,
        };
        frame.render_widget(
            Block::default()
                .borders(Borders::ALL)
                .title(Line::from(prompt.hint.as_str())),
            rect,
        );
        let inner = Block::default()
            .borders(Borders::ALL)
            .title(Line::from(prompt.hint.as_str()))
            .inner(rect);
        let text = format!("> {}", prompt.input);
        let para = Paragraph::new(text);
        frame.render_widget(para, inner);
        let cx = inner.x + 2 + prompt.input.len() as u16;
        let cy = inner.y + 1;
        frame.set_cursor(
            cx.min(area.width.saturating_sub(1)),
            cy.min(area.height.saturating_sub(1)),
        );
    }
    // ----- Modal editing -----

    #[allow(unused_variables)]
    fn handle_normal_key(
        &mut self,
        code: &KeyEventCode,
        modifiers: &quickshelf::event::KeyModifiers,
        state: &mut AppState,
    ) -> EventOutcome {
        // If we have a pending operator, this key is the motion (or operator repeat).
        if let Some(op) = self.pending_op.take() {
            return self.execute_operator_motion(op, code, modifiers, state);
        }

        let action_name = self.keymap.resolve(code.clone(), modifiers.clone());

        match action_name.map(|s| s.to_string()).as_deref() {
            Some("enter_insert") | Some("insert") => {
                self.model.enter_insert();
                EventOutcome::Consumed
            }
            Some("enter_visual") | Some("visual") => {
                self.start_visual(VisualMode::Char);
                EventOutcome::Consumed
            }
            Some("delete_op") => {
                self.pending_op = Some(PendingOp::Delete);
                self.model.set_status("-- DELETE OPERATOR --");
                EventOutcome::Consumed
            }
            Some("yank_op") => {
                self.pending_op = Some(PendingOp::Yank);
                self.model.set_status("-- YANK OPERATOR --");
                EventOutcome::Consumed
            }
            Some("change_op") => {
                self.pending_op = Some(PendingOp::Change);
                self.model.set_status("-- CHANGE OPERATOR --");
                EventOutcome::Consumed
            }
            Some("delete_char") => {
                self.model.push_undo();
                let row = self.model.buffer.cursor_row;
                let col = self.model.buffer.cursor_col;
                if col < self.model.buffer.rows[row].char_count() {
                    let deleted = self.model.buffer.delete_range((row, col), (row, col + 1));
                    if !deleted.is_empty() {
                        self.register = deleted;
                    }
                }
                self.model.set_status("deleted");
                EventOutcome::Consumed
            }
            Some("put_after") | Some("put") => {
                if !self.register.is_empty() {
                    self.model.push_undo();
                    self.model.buffer.put(&self.register, true);
                    self.model.set_status("put after");
                }
                EventOutcome::Consumed
            }
            Some("put_before") => {
                if !self.register.is_empty() {
                    self.model.push_undo();
                    self.model.buffer.put(&self.register, false);
                    self.model.set_status("put before");
                }
                EventOutcome::Consumed
            }
            Some("undo") => {
                if self.model.undo() {
                    self.model.enter_normal();
                }
                EventOutcome::Consumed
            }
            Some("redo") => {
                if self.model.redo() {
                    self.model.enter_normal();
                }
                EventOutcome::Consumed
            }
            Some(name) => {
                let result = self.actions.dispatch(&mut self.model, name, None);
                self.apply_outcome(result, state);
                EventOutcome::Consumed
            }
            None => match code {
                KeyEventCode::Char('h') => {
                    self.model.buffer.move_left();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('j') => {
                    self.model.buffer.move_down();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('k') => {
                    self.model.buffer.move_up();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('l') => {
                    self.model.buffer.move_right();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('w') => {
                    self.model.buffer.move_word_next();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('b') => {
                    self.model.buffer.move_word_prev();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('e') => {
                    self.model.buffer.move_word_end();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('0') => {
                    self.model.buffer.move_home();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('$') => {
                    self.model.buffer.move_end();
                    EventOutcome::Consumed
                }
                KeyEventCode::Char('g') => EventOutcome::Consumed,
                KeyEventCode::Char('G') => {
                    self.model.buffer.move_doc_end();
                    EventOutcome::Consumed
                }
                _ => EventOutcome::Ignored,
            },
        }
    }

    #[allow(unused_variables)]
    fn handle_insert_key(
        &mut self,
        code: &KeyEventCode,
        modifiers: &quickshelf::event::KeyModifiers,
        state: &mut AppState,
    ) -> EventOutcome {
        match code {
            KeyEventCode::Esc => {
                self.model.enter_normal();
                EventOutcome::Consumed
            }
            KeyEventCode::Char(c) if !modifiers.ctrl && !modifiers.alt && !modifiers.super_key => {
                self.model.buffer.insert_char(*c);
                EventOutcome::Consumed
            }
            KeyEventCode::Backspace => {
                self.model.buffer.delete_backward();
                EventOutcome::Consumed
            }
            KeyEventCode::Delete => {
                self.model.buffer.delete_forward();
                EventOutcome::Consumed
            }
            KeyEventCode::Enter => {
                self.model.buffer.insert_newline();
                EventOutcome::Consumed
            }
            KeyEventCode::Tab => {
                self.model.buffer.insert_tab(self.model.config.tab_width);
                EventOutcome::Consumed
            }
            _ => {
                let action_name = self.keymap.resolve(code.clone(), modifiers.clone());
                if let Some(name) = action_name {
                    let result = self.actions.dispatch(&mut self.model, name, None);
                    self.apply_outcome(result, state);
                    EventOutcome::Consumed
                } else {
                    EventOutcome::Ignored
                }
            }
        }
    }

    #[allow(unused_variables)]
    fn handle_visual_key(
        &mut self,
        code: &KeyEventCode,
        modifiers: &quickshelf::event::KeyModifiers,
        state: &mut AppState,
    ) -> EventOutcome {
        match code {
            KeyEventCode::Esc => {
                self.stop_visual();
                EventOutcome::Consumed
            }
            KeyEventCode::Char('v') => {
                self.stop_visual();
                EventOutcome::Consumed
            }
            KeyEventCode::Char('d') => {
                self.execute_operator_on_visual(PendingOp::Delete, state);
                EventOutcome::Consumed
            }
            KeyEventCode::Char('y') => {
                self.execute_operator_on_visual(PendingOp::Yank, state);
                EventOutcome::Consumed
            }
            KeyEventCode::Char('c') => {
                self.execute_operator_on_visual(PendingOp::Change, state);
                EventOutcome::Consumed
            }
            KeyEventCode::Char('h')
            | KeyEventCode::Char('j')
            | KeyEventCode::Char('k')
            | KeyEventCode::Char('l')
            | KeyEventCode::Char('w')
            | KeyEventCode::Char('b')
            | KeyEventCode::Char('e')
            | KeyEventCode::Char('0')
            | KeyEventCode::Char('$')
            | KeyEventCode::Left
            | KeyEventCode::Right
            | KeyEventCode::Up
            | KeyEventCode::Down
            | KeyEventCode::Home
            | KeyEventCode::End => {
                self.handle_normal_key(code, modifiers, state);
                EventOutcome::Consumed
            }
            _ => EventOutcome::Ignored,
        }
    }

    fn start_visual(&mut self, mode: VisualMode) {
        self.visual_mode = mode;
        self.visual_start = Some((self.model.buffer.cursor_row, self.model.buffer.cursor_col));
        self.model.enter_visual();
    }

    fn stop_visual(&mut self) {
        self.visual_start = None;
        self.model.enter_normal();
    }

    fn visual_range(&self) -> Option<((usize, usize), (usize, usize))> {
        let start = self.visual_start?;
        let end = (self.model.buffer.cursor_row, self.model.buffer.cursor_col);
        if start > end {
            Some((end, start))
        } else {
            Some((start, end))
        }
    }

    #[allow(unused_variables)]
    fn execute_operator_motion(
        &mut self,
        op: PendingOp,
        code: &KeyEventCode,
        modifiers: &quickshelf::event::KeyModifiers,
        state: &mut AppState,
    ) -> EventOutcome {
        let start = (self.model.buffer.cursor_row, self.model.buffer.cursor_col);

        let end = match code {
            KeyEventCode::Char('h') => {
                self.model.buffer.move_left();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('j') => {
                self.model.buffer.move_down();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('k') => {
                self.model.buffer.move_up();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('l') => {
                self.model.buffer.move_right();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('w') => {
                self.model.buffer.move_word_next();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('b') => {
                self.model.buffer.move_word_prev();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('e') => {
                self.model.buffer.move_word_end();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('0') => {
                self.model.buffer.move_home();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('$') => {
                self.model.buffer.move_end();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('g') => {
                self.model.buffer.move_doc_start();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('G') => {
                self.model.buffer.move_doc_end();
                (self.model.buffer.cursor_row, self.model.buffer.cursor_col)
            }
            KeyEventCode::Char('d') => {
                self.model.push_undo();
                let line_text = self.model.buffer.delete_line();
                self.register = line_text;
                self.model.set_status("deleted line");
                return EventOutcome::Consumed;
            }
            KeyEventCode::Char('y') => {
                self.register = self.model.buffer.yank_line();
                self.model.set_status("yanked line");
                return EventOutcome::Consumed;
            }
            KeyEventCode::Char('c') => {
                self.model.push_undo();
                let _ = self.model.buffer.delete_line();
                self.model.enter_insert();
                self.model.set_status("-- INSERT --");
                return EventOutcome::Consumed;
            }
            KeyEventCode::Char('x') => {
                self.model.push_undo();
                let row = self.model.buffer.cursor_row;
                let col = self.model.buffer.cursor_col;
                if col < self.model.buffer.rows[row].char_count() {
                    let deleted = self.model.buffer.delete_range((row, col), (row, col + 1));
                    if !deleted.is_empty() {
                        self.register = deleted;
                    }
                }
                self.model.set_status("deleted char");
                return EventOutcome::Consumed;
            }
            _ => {
                self.model.set_status("operation cancelled");
                return EventOutcome::Consumed;
            }
        };

        let (start, end) = if start <= end {
            (start, end)
        } else {
            (end, start)
        };

        match op {
            PendingOp::Delete => {
                self.model.push_undo();
                let deleted = self.model.buffer.delete_range(start, end);
                if !deleted.is_empty() {
                    self.register = deleted;
                }
                self.model.set_status("deleted");
            }
            PendingOp::Yank => {
                let yanked = self.model.buffer.yank_range(start, end);
                self.register = yanked;
                self.model.set_status("yanked");
            }
            PendingOp::Change => {
                self.model.push_undo();
                let _deleted = self.model.buffer.delete_range(start, end);
                self.model.enter_insert();
                self.model.set_status("-- INSERT --");
            }
        }

        self.ensure_cursor_visible();
        EventOutcome::Consumed
    }

    #[allow(unused_variables)]
    fn execute_operator_on_visual(&mut self, op: PendingOp, state: &mut AppState) -> EventOutcome {
        let Some((start, end)) = self.visual_range() else {
            self.stop_visual();
            return EventOutcome::Consumed;
        };

        match op {
            PendingOp::Delete => {
                self.model.push_undo();
                let deleted = self.model.buffer.delete_range(start, end);
                if !deleted.is_empty() {
                    self.register = deleted;
                }
                self.model.set_status("deleted selection");
            }
            PendingOp::Yank => {
                let yanked = self.model.buffer.yank_range(start, end);
                self.register = yanked;
                self.model.set_status("yanked selection");
            }
            PendingOp::Change => {
                self.model.push_undo();
                let _deleted = self.model.buffer.delete_range(start, end);
                self.model.enter_insert();
                self.model.set_status("-- INSERT --");
            }
        }

        self.stop_visual();
        self.ensure_cursor_visible();
        EventOutcome::Consumed
    }
}

impl Component for Editor {
    fn id(&self) -> ComponentId {
        ComponentId::new("editor")
    }

    fn wants_focus(&self) -> bool {
        true
    }

    fn render(&self, frame: &mut Frame, area: Rect, state: &AppState) {
        let _ = state;
        let bg = Block::default().style(Style::default().bg(Color::Rgb(33, 38, 45)));
        frame.render_widget(bg, area);

        let height = area.height;
        let browser_open = self.model.browser_open;
        let browser_width = if browser_open { BROWSER_WIDTH } else { 0 };
        let editor_x = browser_width;

        // Refresh browser contents lazily when it is opened or the dir changes.
        // This is a read-only render path; population happens in handle_event,
        // but guard here too so a freshly opened browser shows content.
        if browser_open
            && (self.model.browser_items.is_empty()
                || self.model.browser_dir != self.model.current_dir())
        {
            // Cannot mutate from &self; population is done in handle_event.
        }

        if browser_open {
            let browser_area = Rect {
                x: 0,
                y: 0,
                width: browser_width,
                height: height.saturating_sub(STATUS_HEIGHT),
            };
            self.render_browser(frame, browser_area);
        }

        let editor_width = area.width.saturating_sub(editor_x);
        let editor_area = Rect {
            x: editor_x,
            y: 0,
            width: editor_width,
            height: height.saturating_sub(STATUS_HEIGHT),
        };
        self.render_buffer(frame, editor_area);

        let status_area = Rect {
            x: 0,
            y: height.saturating_sub(STATUS_HEIGHT),
            width: area.width,
            height: STATUS_HEIGHT,
        };
        if self.model.prompt.is_some() {
            self.render_prompt(
                frame,
                Rect {
                    x: 0,
                    y: status_area.y,
                    width: area.width,
                    height: 3,
                },
            );
        } else {
            self.render_status(frame, status_area);
        }

        if self.model.prompt.is_none() {
            let buffer = &self.model.buffer;
            let scroll_col = buffer.scroll_col;
            let ln = if self.model.config.show_line_numbers {
                LINE_NUMBER_WIDTH as usize
            } else {
                0
            };
            let cx = editor_x + ln as u16 + buffer.cursor_col.saturating_sub(scroll_col) as u16;
            let cy = buffer.cursor_row.saturating_sub(buffer.scroll_row) as u16;
            frame.set_cursor(
                cx.min(area.width.saturating_sub(1)),
                cy.min(height.saturating_sub(STATUS_HEIGHT).saturating_sub(1)),
            );
        }
    }

    fn handle_event(&mut self, event: &Event, state: &mut AppState) -> EventOutcome {
        match event {
            Event::Key(key) => {
                if self.model.prompt.is_some() {
                    return self.handle_prompt_key(&key.code);
                }
                // Keep the file browser populated when open.
                if self.model.browser_open
                    && (self.model.browser_items.is_empty()
                        || self.model.browser_dir != self.model.current_dir())
                {
                    self.refresh_browser();
                }
                if self.model.browser_open {
                    if let Some(outcome) = self.handle_browser_key(&key.code) {
                        return outcome;
                    }
                }
                let code = key.code.clone();
                let modifiers = key.modifiers.clone();
                let result = match self.model.mode {
                    crate::model::Mode::Normal => self.handle_normal_key(&code, &modifiers, state),
                    crate::model::Mode::Insert => self.handle_insert_key(&code, &modifiers, state),
                    crate::model::Mode::Visual => self.handle_visual_key(&code, &modifiers, state),
                };
                self.ensure_cursor_visible();
                result
            }
            Event::Mouse(m) => {
                if self.model.prompt.is_some() {
                    return EventOutcome::Ignored;
                }
                self.handle_mouse(m)
            }
            Event::Resize(w, h) => {
                self.model.screen_rows = *h as usize;
                self.model.screen_cols = *w as usize;
                EventOutcome::Consumed
            }
            _ => EventOutcome::Ignored,
        }
    }
}

impl Default for Editor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apply_quit_stops_app() {
        let mut editor = Editor::new();
        let mut state = AppState::new();
        state.running = true;
        editor.apply_outcome(ActionOutcome::Quit, &mut state);
        assert!(!state.running);
    }
}
