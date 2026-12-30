# oha - progress

## Goal
Rewrite the `oha` terminal text editor in Rust, built on github.com/xehhq/quickShelf,
with configurable keybinds, custom functions callable via keybind, mouse support,
CI/CD for building/releasing, and an installer script.

## Status
- Planning: repository explored (C editor in src/main.c), quickshelf cloned and
  inspected (git dep, ratatui 0.27, crossterm 0.27, not on crates.io).
- All compilation errors fixed:
  - src/actions.rs: find_next/find_prev borrow conflicts (model.search held
    mutably via `s` across model.go_to_match()/set_status() calls). Restructured
    to extract (idx, total) in a scoped match before mutating model.
  - src/buffer.rs: insert_newline removed dead split_at(col) line; delete_backward
    replaced self.current_row_mut() with &mut self.rows[...] to avoid double
    mutable borrow after rows.remove().
  - src/editor.rs: key.code/key.modifiers cloned instead of moved out of shared
    &KeyCodeEvent reference; keymap.resolve() result extracted to owned String
    before mutable actions.dispatch() borrow; renamed `action` to `action_name`.
  - src/keymap.rs: load() serializes parsed key+modifiers to String for binds
    HashMap (was inserting KeyEventCode); defaults() calls parse_key(key)
    directly instead of parse_key(code_from_string(key)) (type mismatch);
    removed unused code_from_string(); added KeyEventCode::BackTab to
    code_to_string(); fixed test parse_modifiers() to use modifiers_from_string()
    separately instead of accessing nonexistent .modifiers/.code on KeyEventCode.
  - src/model.rs: go_to_match extracts (row, col) in scoped block where
    self.search is borrowed, then mutates self.buffer after borrow ends.

## Milestones
- [ ] Cargo project builds `oha` depending on quickshelf (git)
- [ ] Editor buffer: load/save, cursor, scroll, dirty tracking
- [ ] Components: editor, file browser, status bar, prompt
- [ ] Keybind system: TOML config, built-in + custom/exec commands
- [ ] Mouse support
- [ ] Syntax highlighting (basic C/shell)
- [ ] CI/CD workflows (build+test, release)
- [ ] install.sh installer
- [ ] README updated
- [ ] `cargo build --release`, `cargo test` pass; binary runs

## Verification
- `cargo build --release` produces `target/release/oha` (pending CI run)
- `cargo test` passes (pending CI run)
- `./oha test.txt` opens and saves (pending CI run)
