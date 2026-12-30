use oha_lib::Editor;
use quickshelf::{App, AppConfig};

fn main() -> std::io::Result<()> {
    let mut app = App::new()?;
    // Apply editor-specific title; quickshelf config drives window dressing.
    app.config.set_title("oha");
    app.add_component(Box::new(Editor::new()));
    app.run()
}
