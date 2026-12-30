//! oha_lib — the oha text editor core, built on github.com/xehhq/quickShelf.

pub mod actions;
pub mod buffer;
pub mod editor;
pub mod keymap;
pub mod model;
pub mod syntax;

pub use editor::Editor;
pub use model::EditorModel;
