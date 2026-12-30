# Changelog

## [Unreleased]

### Added

- Modal editing: Normal, Insert, Visual modes driven by shortcuts (no colon commands)
- Nvim-style motions: h/j/k/l, w/b/e, 0/$, gg/G
- Operators: d (delete), y (yank), c (change), x (delete char) with motion sequences
- Put: p (after), P (before) from register
- Undo/redo: u, Ctrl-r with bounded stack
- Visual mode selection with d/y/c operators on selection
- Mode indicator in status bar (NORMAL/INSERT/VISUAL)
- Buffer methods: delete_range, yank_range, delete_line, yank_line, put
- 18 new unit tests for motions, operators, yank/put

### Changed

- README.md: documented modal editing and shortcut reference
- docs/config.md: added Normal/Insert/Visual mode keybind tables
- Status bar now shows current mode instead of input mode toggle

### Fixed

- Borrow checker conflicts in actions.rs, buffer.rs, editor.rs, model.rs
- Missing KeyEventCode::BackTab variant in keymap.rs
- Type mismatches in keymap.rs load() and defaults()
- Broken keymap test parse_modifiers()

## [0.1.0] - 2026-12-30

- Initial Rust rewrite scaffold
- Cargo project with quickshelf git dependency
- Core buffer, editor model, actions, keymap, syntax modules
