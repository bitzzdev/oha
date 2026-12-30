# oha - issues

## Open

- quickshelf is not on crates.io; editor depends on it via git
  (https://github.com/xehhq/quickShelf.git). Pin a rev for reproducibility.
- Custom "functions" are realized as named actions/commands (built-in editor
  commands + external `exec` commands) bound to keys via TOML; no arbitrary
  runtime code execution from config (by design, safety).
- CI/CD workflows added but not yet verified (no CI runs yet).

## Resolved

- Compilation errors across actions.rs, buffer.rs, editor.rs, keymap.rs, model.rs
  (borrow checker conflicts, missing BackTab variant, broken test). All fixed
  via scoped borrows and .clone() on non-Copy key event fields.
