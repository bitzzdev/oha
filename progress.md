# oha - progress

## Goal
Rewrite the `oha` terminal text editor in Rust, built on github.com/xehhq/quickShelf,
with configurable keybinds, custom functions callable via keybind, mouse support,
CI/CD for building/releasing, and an installer script. Now adding Neovim-style
modal editing driven entirely by shortcuts (no colon commands).

## Status
- All compilation errors fixed and CI green on dev at edc04c6.
- CI/CD workflows added (.github/workflows/ci.yml, .github/workflows/release.yml).
- Installer script added (install.sh).
- Documentation updated (README.md, CHANGELOG.md, docs/config.md).
- README.md markdown syntax fixed (inline code spans no longer backslash-escaped).
- README.md uses `cargo` commands instead of `make`.
- Pre-prod promoted to c034917 on both GitHub and GitLab.
- GITLAB_TOKEN missing - recorded in CURRENT_ISSUES.md.
- Phase 1 modal editing implemented: Normal/Insert/Visual modes, motions, operators,
  undo/redo, visual selection, mode indicator in status bar.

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
- [x] `cargo build --release`, `cargo test` pass; binary runs (CI verified)
- [x] Modal editing: Normal/Insert/Visual modes
- [x] Core motions: h/j/k/l, w/b/e, 0/$, gg/G
- [x] Operators: d (delete), y (yank), c (change), x (delete char)
- [x] Put: p (after), P (before)
- [x] Undo/redo: u, Ctrl-r
- [x] Visual mode selection with operators
- [x] Mode indicator in status bar
- [ ] Text objects (iw, aw, is, as, i", a")
- [ ] Marks and named registers
- [ ] Windows/buffers (split, vsplit, buffer switching)
- [ ] Search and replace
- [ ] Macros (q record, @ playback, dot repeat)

## Verification
- CI green on dev at edc04c6 (fmt, lint, debug-build, release-build, unit-tests all success)
- Pre-prod synced to c034917 on GitHub and GitLab
- `./oha test.txt` opens and saves (pending smoke test - TUI requires terminal)
- 25 unit tests pass (buffer, keymap, editor, syntax)
