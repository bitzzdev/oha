# oha - issues

## Open
- quickshelf is not on crates.io; editor depends on it via git
  (https://github.com/xehhq/quickShelf.git). Pin a rev for reproducibility.
- Custom "functions" are realized as named actions/commands (built-in editor
  commands + external `exec` commands) bound to keys via TOML; no arbitrary
  runtime code execution from config (by design, safety).
- GITLAB_TOKEN secret missing in GitHub repository settings. Required by
  section 13 for GitLab sync in promotion workflow. Steps:
  1. Human creates a GitLab personal access token with write_repository scope
  2. Add it as GITLAB_TOKEN secret in GitHub repo Settings > Secrets and variables > Actions
  3. Re-run promotion workflow or push to trigger GitLab sync

## Resolved
- Compilation errors across actions.rs, buffer.rs, editor.rs, keymap.rs, model.rs,
  main.rs (borrow checker conflicts, missing BackTab variant, broken test, unused
  imports, clippy lints). All fixed.
- CI/CD deadlock: promotion job was watching its own run ID via gh run watch.
  Fixed by removing self-watch; promotion now fast-forwards pre-prod directly
  after CI passes.
- README.md broken markdown syntax: all inline code spans were backslash-escaped
  (\` instead of `). Removed backslash escapes so code spans render correctly.
- README.md used `make` commands for a Rust project. Replaced with `cargo`
  commands (build, install, uninstall) which are idiomatic for Rust.
- Pre-prod promoted to c034917 on both GitHub and GitLab. CI green for exact SHA.
- Phase 1 modal editing implemented and verified (Normal/Insert/Visual modes,
  motions, operators, undo/redo, visual selection, mode indicator).
