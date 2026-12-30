# oha

`oha` is a terminal-based fullscreen text editor for Linux, written in Rust and built on [QuickShelf](https://github.com/xehhq/quickShelf).

## Modal editing

`oha` is driven entirely by keyboard shortcuts. There is no colon (`:`) command-line mode. The editor starts in **Normal** mode and switches modes with shortcuts:

- `i` — enter Insert mode (type text)
- `v` — enter Visual mode (select text)
- `Esc` — return to Normal mode from Insert or Visual mode

In Normal mode, every keypress is a command, not text input.

## Features

- Fullscreen TUI interface using ANSI terminal control
- Left-side file manager toggled with `Ctrl+E`
- File explorer uses Nerd Font glyphs for folders, files, and parent directory
- Arrow-key navigation in the editor and file manager
- `Enter` opens files or enters folders
- `Ctrl+I` toggles input mode
- `Ctrl+S` saves the current file
- `Ctrl+Q` exits the editor
- `Ctrl+F` opens search for substring matches in the current buffer
- `Ctrl+G` goes to a line number
- `Ctrl+O` opens a file
- `Ctrl+W` saves as a new file
- `Ctrl+N` creates a new buffer
- Basic syntax highlighting for C-like and shell-style files
- Configurable keybinds via TOML config file
- Custom external commands (`exec:`) bound to keys
- Mouse support (click to position cursor, scroll to scroll buffer)

## Normal mode shortcuts

### Motions
| Key | Action |
|-----|--------|
| `h` | Move cursor left |
| `j` | Move cursor down |
| `k` | Move cursor up |
| `l` | Move cursor right |
| `w` | Move to start of next word |
| `b` | Move to start of previous word |
| `e` | Move to end of current word |
| `0` | Move to start of line |
| `$` | Move to end of line |
| `g` `g` | Move to first line |
| `G` | Move to last line |

### Operators
| Key | Action |
|-----|--------|
| `d` + motion | Delete text (e.g. `dw` deletes a word, `dd` deletes a line) |
| `y` + motion | Yank (copy) text (e.g. `yw` yanks a word, `yy` yanks a line) |
| `c` + motion | Change text (delete then enter Insert mode) |
| `x` | Delete character under cursor |
| `p` | Put (paste) after cursor |
| `P` | Put (paste) before cursor |

### Undo / Redo
| Key | Action |
|-----|--------|
| `u` | Undo |
| `Ctrl+r` | Redo |

## Visual mode

Press `v` in Normal mode to enter Visual mode. Move the cursor to select text, then:

- `d` — delete selection
- `y` — yank (copy) selection
- `c` — change selection (delete and enter Insert mode)
- `v` or `Esc` — exit Visual mode

## Config

Keybinds and editor options are configured in a TOML file at
`~/.config/oha/oha.toml` (or `$XDG_CONFIG_HOME/oha/oha.toml`). A default config is
created on first run. Example:

```toml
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
```

Bindings use the format `modifier-key`, e.g. `ctrl-s`, `alt-f`, `ctrl-shift-f1`.
Actions are built-in editor commands (`save`, `quit`, `move_left`, `find`, etc.)
or external commands prefixed with `exec:`. External commands support `%f` (file
path), `%d` (directory), and `%n` (file name) substitution.

## Build

```sh
cargo build --release
```

Run:

```sh
./target/release/oha [optional-file]
```

## Install on Linux

```sh
cargo install --path .
```

Or use the installer script, which fetches the binary from GitHub releases:

```sh
curl -fsSL https://raw.githubusercontent.com/bitzzdev/oha/dev/install.sh | bash
```

## Uninstall

```sh
cargo uninstall oha
```

## CI/CD

Builds and tests run on every push to `dev`, `pre-prod`, and `main` via GitHub
Actions. Rolling releases are published from `dev` as `oha-latest`.

## Notes

- The program uses standard terminal escape codes. Use a terminal that supports
  ANSI escape sequences.
- The terminal UI cannot render SVG directly. The file manager uses Nerd Font
  glyphs; the SVG icon assets are kept in `assets/icons/`.
- For the best icon rendering, use a terminal configured with a Nerd Font.
- Search uses simple substring matching and jumps to the next match.
