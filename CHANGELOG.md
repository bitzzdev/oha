# Changelog

## [Unreleased]

### Added

- Rust rewrite of oha built on QuickShelf
- Configurable keybinds via TOML config file
- Custom external commands (exec:) bound to keys
- Mouse support (click, scroll, wheel)
- File browser with directory navigation
- Search with match highlighting
- Basic syntax highlighting for C-like and shell-style files
- GitHub Actions CI/CD workflows (build, test, release)
- Installer script (install.sh)
- Rolling releases published from dev as oha-latest

### Fixed

- Borrow checker conflicts in actions.rs, buffer.rs, editor.rs, model.rs
- Missing KeyEventCode::BackTab variant in keymap.rs
- Type mismatches in keymap.rs load() and defaults()
- Broken keymap test parse_modifiers()

## [0.1.0] - 2026-12-30

- Initial Rust rewrite scaffold
- Cargo project with quickshelf git dependency
- Core buffer, editor model, actions, keymap, syntax modules
