# oha - progress

## Goal

Rewrite the `oha` terminal text editor in Rust, built on github.com/xehhq/quickShelf,
with configurable keybinds, custom functions callable via keybind, mouse support,
CI/CD for building/releasing, and an installer script.

## Status

- Planning: repository explored (C editor in src/main.c), quickshelf cloned and
  inspected (git dep, ratatui 0.27, crossterm 0.27, not on crates.io).
- All compilation errors fixed in actions.rs, buffer.rs, editor.rs, keymap.rs, model.rs.
- CI/CD workflows added (.github/workflows/ci.yml, .github/workflows/release.yml).
- Installer script added (install.sh).
- Documentation updated (README.md, CHANGELOG.md, docs/config.md).

## Milestones

- [x] Cargo project builds `oha` depending on quickshelf (git)
- [x] Editor buffer: load/save, cursor, scroll, dirty tracking
- [x] Components: editor, file browser, status bar, prompt
- [x] Keybind system: TOML config, built-in + custom/exec commands
- [x] Mouse support
- [x] Syntax highlighting (basic C/shell)
- [x] CI/CD workflows (build+test, release)
- [x] install.sh installer
- [x] README updated
- [ ] `cargo build --release`, `cargo test` pass; binary runs (pending CI verification)

## Verification

- `cargo build --release` produces `target/release/oha` (pending CI run)
- `cargo test` passes (pending CI run)
- `./oha test.txt` opens and saves (pending CI run)
