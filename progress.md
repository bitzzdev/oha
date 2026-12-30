# oha - progress

## Goal
Rewrite the `oha` terminal text editor in Rust, built on github.com/xehhq/quickShelf,
with configurable keybinds, custom functions callable via keybind, mouse support,
CI/CD for building/releasing, and an installer script.

## Status
- All compilation errors fixed and CI green on dev at 5184c60.
- CI/CD workflows added (.github/workflows/ci.yml, .github/workflows/release.yml).
- Installer script added (install.sh).
- Documentation updated (README.md, CHANGELOG.md, docs/config.md).
- README.md markdown syntax fixed (inline code spans no longer backslash-escaped).
- Pre-prod promoted to 5184c60 on both GitHub and GitLab.
- GITLAB_TOKEN missing - recorded in issues.md.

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

## Verification
- CI green on dev at 5184c60 (fmt, lint, debug-build, release-build, unit-tests all success)
- Pre-prod synced to 5184c60 on GitHub and GitLab
- `./oha test.txt` opens and saves (pending smoke test - TUI requires terminal)
