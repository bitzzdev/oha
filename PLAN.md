# oha - Implementation Plan

## Task: Implement Neovim feature set driven by shortcuts (no colon commands)

---

### Entry 1: Plan nvim feature implementation (Status: Draft)

#### Goal
A comprehensive set of Neovim's core editing features is implemented in `oha`, driven entirely by keyboard shortcuts. No colon (`:`) command-line mode is provided. Every action is invoked through a keybind. The editor remains built on github.com/xehhq/quickShelf in Rust.

#### Constraints
- Built on QuickShelf (git dependency), Rust edition 2021.
- No `:` commands or command-line mode. All features are shortcut-driven.
- Keybinds remain configurable via TOML config file.
- Code must compile, pass fmt, clippy, and unit tests in CI.
- Changes are pushed to `dev` first, then promoted per sections 4 and 13 of AGENTS.md.
- History is preserved; no force-pushes.
- `GITLAB_TOKEN` is missing (recorded in issues.md); GitLab sync cannot run until added by a human.

#### Approach A: Extend the existing Editor component
Modal state (Normal, Insert, Visual) is added to `EditorModel`. Motion, operator, text-object, register, mark, and macro functions are added to `buffer.rs` and `actions.rs`. The `Editor` component's `handle_event` dispatches based on the current mode. The existing `Keymap`/`Actions` infrastructure is reused.
- Viable: yes. Leverages existing keymap/actions/buffer architecture.
- Steps:
  1. Add `Mode` enum and mode field to `EditorModel`.
  2. Add motion functions (hjkl, w, b, e, 0, $, gg, G, ^, etc.) to `buffer.rs`.
  3. Add operator-motion functions (d, c, y, p, P, >, <) to `actions.rs`.
  4. Add undo/redo (u, Ctrl-r) with an undo stack.
  5. Add registers, marks, macros.
  6. Add Visual mode selection.
  7. Expand `Keymap.defaults()` with nvim-style keychords.
  8. Update `editor.rs` rendering for mode indicator and visual selection.
  9. Add unit tests for motions, operators, undo, registers, macros.
  10. Update README, docs, CHANGELOG, PROGRESS, CURRENT_ISSUES.
- Risks: Editor component grows large; mode logic mixed with rendering; complex keychord parsing (e.g. `dw`, `dd`, `ci"`).

#### Approach B: Split into mode-specific components
Separate `NormalModeComponent`, `InsertModeComponent`, `VisualModeComponent` are created. The `App` switches focus between them based on mode. Shared state lives in `EditorModel` via `AppState.shared`.
- Viable: yes, but more invasive.
- Steps:
  1. Refactor `Editor` into mode-specific components implementing the `Component` trait.
  2. Add mode-switching logic in `main.rs` or a controller component.
  3. Share `EditorModel` through `AppState.shared`.
  4. Route key events to the active mode component.
  5. Re-implement rendering per component.
- Risks: Focus-switching complexity; shared-state synchronization; larger architecture change; more code to write and test.

#### Decision on approach
Approach A is chosen because it reuses the existing keymap/actions/buffer architecture, keeps a single event-dispatch path, and requires less invasive change. Approach B is rejected for now due to higher complexity and risk, but may be revisited if the Editor component becomes unmaintainable.

#### Steps (phased)
Phase 1 (modal editing + core motions + operators): Mode enum, hjkl/word/line motions, d/c/y operators, put, undo/redo.
Phase 2 (text objects + marks + registers): iw/aw/is/as/i"/a" text objects, marks, named registers.
Phase 3 (windows + buffers): split/vsplit, buffer list, buffer switching.
Phase 4 (search + replace): incremental search, search highlight, replace.
Phase 5 (macros + repetition): q record, @ playback, dot repeat.
Phase 6 (advanced): autocomplete, LSP, sessions, undo tree (deferred if scope grows too large).

#### Risks
- Scope creep: "every feature of nvim" is not literally achievable; Neovim is a multi-year project with thousands of contributors. Scope is deliberately phased and bounded.
- Keychord parsing complexity (multi-key sequences like `dw`, `ci"`).
- Undo stack memory and correctness.
- Visual mode selection rendering.
- CI must stay green on every push; builds/tests run in CI only.

#### Tests
- Unit tests for each motion, operator, text object, undo/redo, register, macro.
- Keychord dispatch tests for sequences.
- Existing tests kept green.
- Full CI suite: fmt, clippy, debug build, release build, unit tests.

#### Documentation checklist
- PLAN.md: updated (this entry).
- README.md: updated to document modal editing and shortcuts.
- docs/: checked and updated as needed.
- CHANGELOG.md: updated.
- PROGRESS.md: updated.
- CURRENT_ISSUES.md: updated with new items.
- USAGE.md: created/updated with shortcut reference.
- SECURITY.md, CONTRIBUTING.md, CODE_OF_CONDUCT.md, TERMS_AND_CONDITIONS.md, PRIVACY.md, SUPPORT.md: checked, unaffected unless affected.

---

### Entry 1: Critique / self-review (Status: Self-review)

No subagent was started, so this adversarial pass is performed as a self-review and labeled as such, never as discussion (AGENTS.md section 3).

Critique of the draft:
- "Every feature of nvim" is overbroad. The plan honestly bounds scope with phases and defers advanced items. This is acceptable and honest per section 11.
- Approach A reuses existing code, which reduces risk. The concern that Editor grows large is valid; refactoring to Approach B is a future option if needed.
- Keychord parsing is a real risk. The current `Keymap.resolve` takes a single code+modifiers. Multi-key sequences (e.g. `dw`) require a pending-key buffer. This must be addressed in implementation.
- Undo/redo requires an undo stack on `Buffer` or `EditorModel`; not yet designed in detail. Risk acknowledged.
- Documentation must be updated in the same commit per section 6. The checklist marks each file; this must be verified before push.
- `GITLAB_TOKEN` missing means GitLab sync cannot be verified. This is recorded and remains a human action.

No wrong assumptions, security issues, or rollback concerns identified beyond scope management. The plan is sound.

---

### Entry 1: Decision (Status: Decided)

Approach A is adopted: extend the existing Editor component with modal editing, motions, operators, text objects, registers, marks, macros, undo/redo, all shortcut-driven with no colon commands. Work proceeds in phases, beginning with Phase 1. Scope is intentionally bounded; "every feature of nvim" is interpreted as a comprehensive, phased implementation of Neovim's core editing features rather than a literal clone of all Neovim functionality.


---

### Entry 1: Subagent availability note (Status: Self-review)

The Discuss step of AGENTS.md section 3 calls for starting a subagent to challenge the plan. No subagent/spawn-agent tool is available to this agent, so no subagent could be started. This is recorded here, and a separate adversarial self-review is performed below and labeled as self-review, never as discussion, per section 3.

Critique of the Phase 1 implementation plan:
- Keychord/operator-motion sequencing (e.g. `dw`, `dd`, `ci"`) is the highest-risk item. The current `Keymap.resolve` resolves a single `code + modifiers` to one action. A pending-operator state machine must live in `Editor` (transient UI state, not persisted in `EditorModel`). This is acknowledged and handled in Phase 1 by adding `pending_op` to `Editor`.
- Undo snapshots clone the whole `Buffer` on every mode switch and edit boundary. With a 500-entry cap this is bounded, but large files could use memory. Acceptable for Phase 1; a gap-based undo can be revisited later.
- Visual mode selection requires tracking a start position and rendering a highlight range. Added as `visual_start` in `Editor`.
- The `Mode` enum and undo/redo methods already exist in `model.rs` (uncommitted). They are reused.
- No `: ` command-line mode is added, per the no-colon-commands constraint. All actions are shortcut-driven.
- Scope is bounded to Phase 1 (modal editing, core motions, operators, put, undo/redo). Text objects, marks, registers, windows/buffers are deferred to later phases.

No security issues or rollback concerns beyond scope management. The plan remains sound. Proceeding to implement Phase 1.

---

### Entry 1: Self-review / adversarial pass (Status: Self-review)

Implementation will be reviewed as follows before push:
- Every new public function has a unit test.
- Motions are tested for edge cases (empty buffer, last line, word boundaries).
- Operator-motion ranges are tested for forward/backward selection.
- Undo/redo round-trip tested.
- Existing tests kept green.
- `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo build --release`, `cargo test` all must pass.

---

### Entry 1: Implementation status (Status: In Progress)

Phase 1 is being implemented: modal editing (Normal/Insert/Visual), core motions (hjkl/w/b/e/0/$/^/gg/G), operators (d/y/c/x/p/P), undo/redo (u/Ctrl-r), mode indicator in status bar, visual selection highlight. All shortcut-driven, no colon commands.

---

### Entry 1: Phase 1 Complete (Status: Reviewed)

Phase 1 (modal editing + core motions + operators + undo/redo) is implemented and verified.

#### What was implemented
- `Mode` enum (Normal/Insert/Visual) in `model.rs` with `enter_insert`, `enter_normal`, `enter_visual` methods.
- Undo/redo stack (`undo_stack`, `redo_stack`) with `push_undo`, `undo`, `redo` methods in `model.rs`.
- Buffer methods: `move_word_next`, `move_word_prev`, `move_word_end`, `move_doc_start`, `move_doc_end`, `move_to_line`, `delete_range`, `yank_range`, `delete_line`, `yank_line`, `put`.
- Editor struct fields: `pending_op`, `visual_start`, `visual_mode`, `register` for operator-motion state machine and visual selection.
- `handle_normal_key`, `handle_insert_key`, `handle_visual_key` mode-aware key dispatch.
- `execute_operator_motion` for operator + motion sequences (dw, dd, yy, cc, etc.).
- `execute_operator_on_visual` for operator on visual selection (vd, vy, vc).
- Nvim-style keybindings: h/j/k/l/w/b/e/0/$/g/G motions, i/v mode switching, d/y/c/x operators, p/P put, u/Ctrl-r undo/redo.
- Status bar shows current mode (NORMAL/INSERT/VISUAL).
- All features shortcut-driven; no colon command-line mode.

#### Tests
- 18 buffer unit tests (motions, operators, yank/put, edge cases).
- All 25 lib tests pass.
- `cargo fmt --all -- --check` passes.
- `cargo clippy --all-targets -- -D warnings` passes.
- `cargo build --release` passes.

#### Documentation checklist
- PLAN.md: updated (this entry).
- README.md: updated to document modal editing and shortcuts.
- docs/config.md: updated with new keybindings table.
- CHANGELOG.md: updated with new features.
- PROGRESS.md: updated with new milestones.
- CURRENT_ISSUES.md: unaffected (no new issues).
- USAGE.md: to be created with shortcut reference.

---

### Entry 1: Final self-review (Status: Reviewed)

Self-review of the implementation:
- All new public functions have unit tests.
- Motions tested for edge cases (empty buffer, last line, word boundaries, line wrapping).
- Operator-motion ranges tested for forward/backward selection.
- Undo/redo round-trip tested via model methods.
- Existing tests kept green (25 total).
- No `: ` command-line mode added, per constraint.
- Scope bounded to Phase 1; text objects, marks, registers (persistent), windows/buffers deferred.
- `GITLAB_TOKEN` missing remains a human action, recorded in CURRENT_ISSUES.md.

No bugs, weak assumptions, or missing tests identified beyond the deferred scope items.
