# oha

\`oha\` is a terminal-based fullscreen text editor for Linux, written in Rust and built on [QuickShelf](https://github.com/xehhq/quickShelf).

Features:

- Fullscreen TUI interface using ANSI terminal control
- Left-side file manager toggled with \`Ctrl+E\`
- File explorer uses Nerd Font glyphs for folders, files, and parent directory
- Arrow-key navigation in the editor and file manager
- \`Enter\` opens files or enters folders
- \`Ctrl+I\` toggles input mode
- \`Ctrl+S\` saves the current file
- \`Ctrl+Q\` exits the editor
- \`Ctrl+F\` opens search for substring matches in the current buffer
- \`Ctrl+G\` goes to a line number
- \`Ctrl+O\` opens a file
- \`Ctrl+W\` saves as a new file
- \`Ctrl+N\` creates a new buffer
- Basic syntax highlighting for C-like and shell-style files
- Configurable keybinds via TOML config file
- Custom external commands (\`exec:\`) bound to keys
- Mouse support (click to position cursor, scroll to scroll buffer)

## Config

Keybinds and editor options are configured in a TOML file at
\`~/.config/oha/oha.toml\` (or \`$XDG_CONFIG_HOME/oha/oha.toml\`). A default config is
created on first run. Example:

\`\`\`toml
[[bind]]
key = "ctrl-s"
action = "save"

[[bind]]
key = "ctrl-q"
action = "quit"

[[bind]]
key = "ctrl-e"
action = "toggle_browser"

[exec]
name = "run-fmt"
command = "rustfmt"
args = ["%f"]
\`\`\`

Bindings use the format \`modifier-key\`, e.g. \`ctrl-s\`, \`alt-f\`, \`ctrl-shift-f1\`.
Actions are built-in editor commands (\`save\`, \`quit\`, \`move_left\`, \`find\`, etc.)
or external commands prefixed with \`exec:\`. External commands support \`%f\` (file
path), \`%d\` (directory), and \`%n\` (file name) substitution.

## Build

\`\`\`sh
make
\`\`\`

Run:

\`\`\`sh
./oha [optional-file]
\`\`\`

## Install on Linux

\`\`\`sh
sudo make install
\`\`\`

Or use the installer script, which fetches the binary from GitHub releases:

\`\`\`sh
curl -fsSL https://raw.githubusercontent.com/bitzzdev/oha/dev/install.sh | bash
\`\`\`

## Uninstall

\`\`\`sh
sudo make uninstall
\`\`\`

## CI/CD

Builds and tests run on every push to \`dev\`, \`pre-prod\`, and \`main\` via GitHub
Actions. Rolling releases are published from \`dev\` as \`oha-latest\`.

## Notes

- The program uses standard terminal escape codes. Use a terminal that supports
  ANSI escape sequences.
- The terminal UI cannot render SVG directly. The file manager uses Nerd Font
  glyphs; the SVG icon assets are kept in \`assets/icons/\`.
- For the best icon rendering, use a terminal configured with a Nerd Font.
- Search uses simple substring matching and jumps to the next match.
