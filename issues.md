# oha - issues

## Open
- quickshelf is not on crates.io; editor depends on it via git
  (https://github.com/xehhq/quickShelf.git). Pin a rev for reproducibility.
- Custom "functions" are realized as named actions/commands (built-in editor
  commands + external `exec` commands) bound to keys via TOML; no arbitrary
  runtime code execution from config (by design, safety).
- `cargo build` and `cargo test` have not been run locally (CI-only policy).
  All compilation fixes applied based on checkpoint error output; CI verification
  pending.

## Resolved
- Compilation errors across actions.rs, buffer.rs, editor.rs, keymap.rs, model.rs:
  - Borrow checker conflicts in find_next/find_prev (actions.rs), go_to_match
    (model.rs), delete_backward (buffer.rs), keymap.resolve dispatch (editor.rs)
  - Moved key.code/key.modifiers out of shared reference (editor.rs)
  - Missing KeyEventCode::BackTab variant in code_to_string (keymap.rs)
  - Type mismatches: parse_key returning KeyEventCode where String expected
    (keymap.rs load()), parse_key(code_from_string(key)) type error
    (keymap.rs defaults())
  - Broken test parse_modifiers accessing nonexistent fields on KeyEventCode
    (keymap.rs)
