# Configuration Reference

## Keybinds

Keybinds are defined in the TOML config file at
`~/.config/oha/oha.toml`. Each bind maps a key to an action:

```toml
[[bind]]
key = "ctrl-s"
action = "save"
```

### Key format

Keys use `modifier-key` syntax. Supported modifiers:

- `ctrl`
- `alt`
- `shift`
- `super`

Examples: `ctrl-s`, `alt-f`, `ctrl-shift-f1`, `ctrl-left`, `enter`, `backspace`.

### Normal mode

The editor starts in Normal mode. Every keypress is a command:

| Key | Action |
|-----|--------|
| `i` | Enter Insert mode |
| `v` | Enter Visual mode |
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
| `d` + motion | Delete text (e.g. `dw`, `dd`) |
| `y` + motion | Yank text (e.g. `yw`, `yy`) |
| `c` + motion | Change text (delete, then Insert mode) |
| `x` | Delete character under cursor |
| `p` | Put (paste) after cursor |
| `P` | Put (paste) before cursor |
| `u` | Undo |
| `Ctrl+r` | Redo |
| `Esc` | Stay in Normal mode / cancel operator |

### Insert mode

| Key | Action |
|-----|--------|
| `Esc` | Enter Normal mode |
| Any printable char | Insert character |
| `Backspace` | Delete character before cursor |
| `Delete` | Delete character after cursor |
| `Enter` | Insert newline |
| `Tab` | Insert tab (configured width) |

### Visual mode

| Key | Action |
|-----|--------|
| `Esc` or `v` | Exit Visual mode |
| `h`/`j`/`k`/`l` | Move cursor (extends selection) |
| `w`/`b`/`e` | Word motions (extends selection) |
| `d` | Delete selection |
| `y` | Yank (copy) selection |
| `c` | Change selection (delete, then Insert mode) |

### Built-in actions

| Action | Description |
|--------|-------------|
| `save` | Save current file |
| `save_as` | Prompt to save as new file |
| `new_file` | Create new buffer |
| `open` | Prompt to open a file |
| `quit` | Quit the editor |
| `toggle_browser` | Show/hide file browser |
| `toggle_input_mode` | Toggle input mode |
| `find` | Open find prompt |
| `find_next` | Jump to next match |
| `find_prev` | Jump to previous match |
| `goto_line` | Go to line number |
| `move_left` | Move cursor left |
| `move_right` | Move cursor right |
| `move_up` | Move cursor up |
| `move_down` | Move cursor down |
| `move_home` | Move to line start |
| `move_end` | Move to line end |
| `move_word_left` | Move to previous word |
| `move_word_right` | Move to next word |
| `scroll_up` | Scroll buffer up |
| `scroll_down` | Scroll buffer down |
| `delete_backward` | Delete character before cursor |
| `delete_forward` | Delete character after cursor |
| `insert_newline` | Insert newline |
| `insert_tab` | Insert tab |
| `insert_char` | Insert typed character |
| `enter_insert` | Enter Insert mode |
| `enter_visual` | Enter Visual mode |
| `delete_op` | Delete operator (awaits motion) |
| `yank_op` | Yank operator (awaits motion) |
| `change_op` | Change operator (awaits motion) |
| `delete_char` | Delete character under cursor |
| `put_after` | Put register after cursor |
| `put_before` | Put register before cursor |
| `undo` | Undo |
| `redo` | Redo |

## External Commands (exec:)

External commands are bound with the `exec:` prefix and support substitution:

- `%f` - current file path
- `%d` - current file directory
- `%n` - current file name

Example:

```toml
[exec]
name = "format"
command = "rustfmt"
args = ["%f"]

[[bind]]
key = "ctrl-b"
action = "exec:format"
```

## Editor Options

The `[editor]` section supports:

| Option | Type | Default | Description |
|--------|------|---------|-------------|
| `tab_width` | integer | 4 | Spaces per tab |
| `show_line_numbers` | boolean | true | Show line numbers |
| `mouse` | boolean | true | Enable mouse support |

Example:

```toml
[editor]
tab_width = 2
show_line_numbers = true
mouse = true
```
