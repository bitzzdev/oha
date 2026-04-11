#include <ctype.h>
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <signal.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <time.h>

#ifdef _WIN32
#include <conio.h>
#include <windows.h>
#include <direct.h>
#define PATH_SEP '\\'
#define getcwd _getcwd
#define chdir _chdir
#define strdup _strdup
#else
#include <termios.h>
#include <unistd.h>
#include <strings.h>
#define PATH_SEP '/'
#endif

#ifndef PATH_MAX
#define PATH_MAX 4096
#endif

#define CTRL_KEY(k) ((k) & 0x1f)
enum editorKey {
    ARROW_LEFT = 1000,
    ARROW_RIGHT,
    ARROW_UP,
    ARROW_DOWN,
    DEL_KEY,
    HOME_KEY,
    END_KEY,
    PAGE_UP,
    PAGE_DOWN
};

typedef struct {
    int size;
    int capacity;
    char *chars;
} erow;

enum highlight_type {
    HL_NORMAL = 0,
    HL_COMMENT,
    HL_STRING,
    HL_NUMBER,
    HL_KEYWORD,
    HL_MATCH
};

typedef struct {
    char name[PATH_MAX];
    char path[PATH_MAX];
    bool is_dir;
} file_entry;

typedef struct {
    int count;
    int capacity;
    file_entry *items;
    int selected;
    int scroll;
    char cwd[PATH_MAX];
} file_browser;

typedef struct {
    char *buf;
    size_t len;
    size_t cap;
} append_buffer;

static void ab_append(append_buffer *ab, const char *s, size_t len);
static void ab_free(append_buffer *ab);

struct editorConfig {
    int cx;
    int cy;
    int rowoff;
    int coloff;
    int screenrows;
    int screencols;
    int numrows;
    erow *row;
    bool dirty;
    bool quit;
    bool input_mode;
    bool browser_open;
    char filename[PATH_MAX];
    char statusmsg[160];
    time_t status_time;
    file_browser browser;
    char search_query[128];
    int search_len;
    int last_match_row;
    int last_match_col;
#ifndef _WIN32
    struct termios orig_termios;
#endif
};

static struct editorConfig E;

static const char *C_KEYWORDS[] = {
    "break", "case", "const", "continue", "default", "do", "else", "enum",
    "extern", "for", "goto", "if", "inline", "return", "sizeof", "static",
    "struct", "switch", "typedef", "union", "volatile", "while", "char",
    "double", "float", "int", "long", "short", "signed", "unsigned", "void",
    "bool", "NULL", NULL
};

static bool editor_is_separator(int c) {
    return c == '\0' || isspace(c) || strchr(",.()+-/*=~%<>[];:", c) != NULL;
}

static const char *editor_file_ext(const char *filename) {
    const char *dot = strrchr(filename, '.');
    return dot ? dot : "";
}

static bool editor_should_highlight_c_like(void) {
    const char *ext = editor_file_ext(E.filename);
    return strcmp(ext, ".c") == 0 || strcmp(ext, ".h") == 0 ||
           strcmp(ext, ".cpp") == 0 || strcmp(ext, ".hpp") == 0 ||
           strcmp(ext, ".cc") == 0 || strcmp(ext, ".java") == 0 ||
           strcmp(ext, ".js") == 0 || strcmp(ext, ".ts") == 0;
}

static bool editor_should_highlight_shell(void) {
    const char *ext = editor_file_ext(E.filename);
    return strcmp(ext, ".sh") == 0 || strcmp(ext, ".bash") == 0 ||
           strcmp(ext, ".zsh") == 0;
}

static int editor_highlight_color(int hl) {
    switch (hl) {
        case HL_COMMENT: return 36;
        case HL_STRING: return 32;
        case HL_NUMBER: return 33;
        case HL_KEYWORD: return 35;
        case HL_MATCH: return 30;
        default: return 37;
    }
}

static bool editor_match_keyword(const char *s, int *kw_len) {
    for (int i = 0; C_KEYWORDS[i]; i++) {
        size_t len = strlen(C_KEYWORDS[i]);
        if (strncmp(s, C_KEYWORDS[i], len) == 0 && editor_is_separator(s[len])) {
            *kw_len = (int)len;
            return true;
        }
    }
    return false;
}

static void editor_append_highlighted_text(append_buffer *ab, const char *text, int len) {
    int prev_hl = HL_NORMAL;
    bool c_like = editor_should_highlight_c_like();
    bool shell_like = editor_should_highlight_shell();
    int i = 0;

    while (i < len) {
        int hl = HL_NORMAL;
        int token_len = 1;

        if (E.search_len > 0 && i + E.search_len <= len &&
            strncmp(&text[i], E.search_query, (size_t)E.search_len) == 0) {
            hl = HL_MATCH;
            token_len = E.search_len;
        } else if ((c_like && i + 1 < len && text[i] == '/' && text[i + 1] == '/') ||
                   (shell_like && text[i] == '#')) {
            hl = HL_COMMENT;
            token_len = len - i;
        } else if (text[i] == '"' || text[i] == '\'') {
            char quote = text[i];
            hl = HL_STRING;
            token_len = 1;
            while (i + token_len < len) {
                if (text[i + token_len] == '\\' && i + token_len + 1 < len) {
                    token_len += 2;
                    continue;
                }
                token_len++;
                if (text[i + token_len - 1] == quote) break;
            }
        } else if (isdigit((unsigned char)text[i]) &&
                   (i == 0 || editor_is_separator(text[i - 1]))) {
            hl = HL_NUMBER;
            token_len = 1;
            while (i + token_len < len &&
                   (isdigit((unsigned char)text[i + token_len]) || text[i + token_len] == '.')) {
                token_len++;
            }
        } else if (c_like && (i == 0 || editor_is_separator(text[i - 1]))) {
            int kw_len = 0;
            if (editor_match_keyword(&text[i], &kw_len)) {
                hl = HL_KEYWORD;
                token_len = kw_len;
            }
        }

        if (hl != prev_hl) {
            char color_buf[16];
            if (hl == HL_MATCH) {
                snprintf(color_buf, sizeof(color_buf), "\x1b[%d;%dm", editor_highlight_color(hl), 43);
            } else {
                snprintf(color_buf, sizeof(color_buf), "\x1b[%dm", editor_highlight_color(hl));
            }
            ab_append(ab, color_buf, strlen(color_buf));
            prev_hl = hl;
        }

        ab_append(ab, &text[i], (size_t)token_len);
        i += token_len;
    }

    if (prev_hl != HL_NORMAL) ab_append(ab, "\x1b[39m\x1b[49m", 10);
}

static const char *browser_icon(const file_entry *item) {
    if (strcmp(item->name, "..") == 0) return "󰉖";
    if (item->is_dir) return "󰉋";
    return "󰈔";
}

static void browser_parent_path(const char *path, char *out, size_t out_size) {
    snprintf(out, out_size, "%s", path && path[0] ? path : ".");
    char *slash1 = strrchr(out, '/');
    char *slash2 = strrchr(out, '\\');
    char *slash = slash1 > slash2 ? slash1 : slash2;

    if (!slash) {
        snprintf(out, out_size, ".");
        return;
    }
    if (slash == out) {
        slash[1] = '\0';
        return;
    }
    *slash = '\0';
}

static void browser_resolve_path(const char *path, char *out, size_t out_size) {
#ifdef _WIN32
    if (_fullpath(out, path, out_size) != NULL) return;
#else
    if (realpath(path, out) != NULL) return;
#endif
    snprintf(out, out_size, "%s", path && path[0] ? path : ".");
}

static void die(const char *fmt, ...) {
    va_list ap;
    fprintf(stderr, "\x1b[2J\x1b[H");
    va_start(ap, fmt);
    vfprintf(stderr, fmt, ap);
    va_end(ap);
    fprintf(stderr, "\r\n");
    exit(1);
}

static void ab_append(append_buffer *ab, const char *s, size_t len) {
    if (ab->len + len >= ab->cap) {
        size_t new_cap = ab->cap ? ab->cap * 2 : 1024;
        while (new_cap < ab->len + len) new_cap *= 2;
        char *new_buf = realloc(ab->buf, new_cap);
        if (!new_buf) die("out of memory");
        ab->buf = new_buf;
        ab->cap = new_cap;
    }
    memcpy(ab->buf + ab->len, s, len);
    ab->len += len;
}

static void ab_free(append_buffer *ab) {
    free(ab->buf);
}

#ifndef _WIN32
static void disable_raw_mode(void) {
    tcsetattr(STDIN_FILENO, TCSAFLUSH, &E.orig_termios);
}

static void enable_raw_mode(void) {
    if (tcgetattr(STDIN_FILENO, &E.orig_termios) == -1) die("tcgetattr failed");
    atexit(disable_raw_mode);

    struct termios raw = E.orig_termios;
    raw.c_iflag &= ~(BRKINT | ICRNL | INPCK | ISTRIP | IXON);
    raw.c_oflag &= ~(OPOST);
    raw.c_cflag |= (CS8);
    raw.c_lflag &= ~(ECHO | ICANON | IEXTEN | ISIG);
    raw.c_cc[VMIN] = 0;
    raw.c_cc[VTIME] = 1;

    if (tcsetattr(STDIN_FILENO, TCSAFLUSH, &raw) == -1) die("tcsetattr failed");
}
#else
static DWORD orig_console_mode;
static HANDLE hStdin;

static void disable_raw_mode(void) {
    SetConsoleMode(hStdin, orig_console_mode);
}

static void enable_raw_mode(void) {
    hStdin = GetStdHandle(STD_INPUT_HANDLE);
    if (!GetConsoleMode(hStdin, &orig_console_mode)) die("GetConsoleMode failed");
    DWORD mode = orig_console_mode;
    mode &= ~(ENABLE_ECHO_INPUT | ENABLE_LINE_INPUT | ENABLE_PROCESSED_INPUT);
    mode |= ENABLE_VIRTUAL_TERMINAL_INPUT;
    if (!SetConsoleMode(hStdin, mode)) die("SetConsoleMode failed");

    HANDLE hStdout = GetStdHandle(STD_OUTPUT_HANDLE);
    DWORD outMode = 0;
    GetConsoleMode(hStdout, &outMode);
    SetConsoleMode(hStdout, outMode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
    atexit(disable_raw_mode);
}
#endif

static int editor_read_key(void) {
#ifdef _WIN32
    int c = _getch();
    if (c == 0 || c == 224) {
        int c2 = _getch();
        switch (c2) {
            case 72: return ARROW_UP;
            case 80: return ARROW_DOWN;
            case 75: return ARROW_LEFT;
            case 77: return ARROW_RIGHT;
            case 71: return HOME_KEY;
            case 79: return END_KEY;
            case 83: return DEL_KEY;
            case 73: return PAGE_UP;
            case 81: return PAGE_DOWN;
        }
        return c2;
    }
    return c;
#else
    char c;
    for (;;) {
        ssize_t nread = read(STDIN_FILENO, &c, 1);
        if (nread == 1) break;
        if (nread == 0) continue;
        if (errno == EAGAIN || errno == EINTR) continue;
        die("read failed: %s", strerror(errno));
    }
    if (c == '\x1b') {
        char seq[3];
        if (read(STDIN_FILENO, &seq[0], 1) != 1) return '\x1b';
        if (read(STDIN_FILENO, &seq[1], 1) != 1) return '\x1b';
        if (seq[0] == '[') {
            if (seq[1] >= '0' && seq[1] <= '9') {
                if (read(STDIN_FILENO, &seq[2], 1) != 1) return '\x1b';
                if (seq[2] == '~') {
                    switch (seq[1]) {
                        case '1': return HOME_KEY;
                        case '3': return DEL_KEY;
                        case '4': return END_KEY;
                        case '5': return PAGE_UP;
                        case '6': return PAGE_DOWN;
                        case '7': return HOME_KEY;
                        case '8': return END_KEY;
                    }
                }
            } else {
                switch (seq[1]) {
                    case 'A': return ARROW_UP;
                    case 'B': return ARROW_DOWN;
                    case 'C': return ARROW_RIGHT;
                    case 'D': return ARROW_LEFT;
                    case 'H': return HOME_KEY;
                    case 'F': return END_KEY;
                }
            }
        }
        return '\x1b';
    }
    return c;
#endif
}

static int get_window_size(int *rows, int *cols) {
#ifdef _WIN32
    CONSOLE_SCREEN_BUFFER_INFO csbi;
    if (!GetConsoleScreenBufferInfo(GetStdHandle(STD_OUTPUT_HANDLE), &csbi)) return -1;
    *cols = csbi.srWindow.Right - csbi.srWindow.Left + 1;
    *rows = csbi.srWindow.Bottom - csbi.srWindow.Top + 1;
    return 0;
#else
    struct winsize ws;
    if (ioctl(STDOUT_FILENO, TIOCGWINSZ, &ws) == -1 || ws.ws_col == 0) return -1;
    *cols = ws.ws_col;
    *rows = ws.ws_row;
    return 0;
#endif
}

static void editor_set_status(const char *fmt, ...) {
    va_list ap;
    va_start(ap, fmt);
    vsnprintf(E.statusmsg, sizeof(E.statusmsg), fmt, ap);
    va_end(ap);
    E.status_time = time(NULL);
}

static void editor_update_window_size(void) {
    if (get_window_size(&E.screenrows, &E.screencols) == -1) die("window size failed");
    E.screenrows -= 2;
}

static void row_ensure_capacity(erow *row, int needed) {
    if (needed <= row->capacity) return;
    int new_cap = row->capacity ? row->capacity * 2 : 32;
    while (new_cap < needed) new_cap *= 2;
    char *chars = realloc(row->chars, (size_t)new_cap);
    if (!chars) die("out of memory");
    row->chars = chars;
    row->capacity = new_cap;
}

static void editor_insert_row(int at, const char *s, size_t len) {
    if (at < 0 || at > E.numrows) return;
    erow *new_rows = realloc(E.row, sizeof(erow) * (size_t)(E.numrows + 1));
    if (!new_rows) die("out of memory");
    E.row = new_rows;
    memmove(&E.row[at + 1], &E.row[at], sizeof(erow) * (size_t)(E.numrows - at));
    E.row[at].size = 0;
    E.row[at].capacity = 0;
    E.row[at].chars = NULL;
    row_ensure_capacity(&E.row[at], (int)len + 1);
    memcpy(E.row[at].chars, s, len);
    E.row[at].chars[len] = '\0';
    E.row[at].size = (int)len;
    E.numrows++;
    E.dirty = true;
}

static void editor_free_rows(void) {
    for (int i = 0; i < E.numrows; i++) free(E.row[i].chars);
    free(E.row);
    E.row = NULL;
    E.numrows = 0;
}

static void row_insert_char(erow *row, int at, int c) {
    if (at < 0 || at > row->size) at = row->size;
    row_ensure_capacity(row, row->size + 2);
    memmove(&row->chars[at + 1], &row->chars[at], (size_t)(row->size - at + 1));
    row->size++;
    row->chars[at] = (char)c;
}

static void row_del_char(erow *row, int at) {
    if (at < 0 || at >= row->size) return;
    memmove(&row->chars[at], &row->chars[at + 1], (size_t)(row->size - at));
    row->size--;
}

static void editor_insert_char(int c) {
    if (E.cy == E.numrows) editor_insert_row(E.numrows, "", 0);
    row_insert_char(&E.row[E.cy], E.cx, c);
    E.cx++;
    E.dirty = true;
}

static void editor_insert_newline(void) {
    if (E.cx == 0) {
        editor_insert_row(E.cy, "", 0);
    } else {
        erow *row = &E.row[E.cy];
        editor_insert_row(E.cy + 1, &row->chars[E.cx], (size_t)(row->size - E.cx));
        row = &E.row[E.cy];
        row->size = E.cx;
        row->chars[E.cx] = '\0';
    }
    E.cy++;
    E.cx = 0;
}

static void editor_del_char(void) {
    if (E.cy == E.numrows) return;
    if (E.cx == 0 && E.cy == 0) return;
    erow *row = &E.row[E.cy];
    if (E.cx > 0) {
        row_del_char(row, E.cx - 1);
        E.cx--;
    } else {
        E.cx = E.row[E.cy - 1].size;
        row_ensure_capacity(&E.row[E.cy - 1], E.row[E.cy - 1].size + row->size + 1);
        memcpy(&E.row[E.cy - 1].chars[E.row[E.cy - 1].size], row->chars, (size_t)row->size + 1);
        E.row[E.cy - 1].size += row->size;
        free(row->chars);
        memmove(&E.row[E.cy], &E.row[E.cy + 1], sizeof(erow) * (size_t)(E.numrows - E.cy - 1));
        E.numrows--;
        E.cy--;
    }
    E.dirty = true;
}

static char *editor_rows_to_string(size_t *buflen) {
    size_t total = 0;
    for (int i = 0; i < E.numrows; i++) total += (size_t)E.row[i].size + 1;
    *buflen = total;
    char *buf = malloc(total ? total : 1);
    if (!buf) die("out of memory");
    char *p = buf;
    for (int i = 0; i < E.numrows; i++) {
        memcpy(p, E.row[i].chars, (size_t)E.row[i].size);
        p += E.row[i].size;
        *p++ = '\n';
    }
    return buf;
}

static void editor_open_file(const char *filename) {
    FILE *fp = fopen(filename, "rb");
    if (!fp) {
        editor_set_status("open failed: %s", strerror(errno));
        return;
    }

    editor_free_rows();
    char line[4096];
    while (fgets(line, sizeof(line), fp)) {
        size_t len = strlen(line);
        while (len > 0 && (line[len - 1] == '\n' || line[len - 1] == '\r')) len--;
        editor_insert_row(E.numrows, line, len);
    }
    fclose(fp);

    snprintf(E.filename, sizeof(E.filename), "%s", filename);
    E.cx = 0;
    E.cy = 0;
    E.rowoff = 0;
    E.coloff = 0;
    E.dirty = false;
    editor_set_status("opened %s", filename);
}

static void editor_save(void) {
    if (E.filename[0] == '\0') {
        editor_set_status("no file selected");
        return;
    }
    size_t len;
    char *buf = editor_rows_to_string(&len);
    FILE *fp = fopen(E.filename, "wb");
    if (!fp) {
        free(buf);
        editor_set_status("save failed: %s", strerror(errno));
        return;
    }
    if (len && fwrite(buf, 1, len, fp) != len) {
        fclose(fp);
        free(buf);
        editor_set_status("save failed");
        return;
    }
    fclose(fp);
    free(buf);
    E.dirty = false;
    editor_set_status("saved %s", E.filename);
}

static void browser_clear(file_browser *b) {
    free(b->items);
    b->items = NULL;
    b->count = 0;
    b->capacity = 0;
    b->selected = 0;
    b->scroll = 0;
}

static void browser_add(file_browser *b, const char *name, const char *path, bool is_dir) {
    if (b->count == b->capacity) {
        int new_cap = b->capacity ? b->capacity * 2 : 32;
        file_entry *new_items = realloc(b->items, sizeof(file_entry) * (size_t)new_cap);
        if (!new_items) die("out of memory");
        b->items = new_items;
        b->capacity = new_cap;
    }
    snprintf(b->items[b->count].name, sizeof(b->items[b->count].name), "%s", name);
    snprintf(b->items[b->count].path, sizeof(b->items[b->count].path), "%s", path);
    b->items[b->count].is_dir = is_dir;
    b->count++;
}

static int file_entry_cmp(const void *a, const void *b) {
    const file_entry *fa = a;
    const file_entry *fb = b;
    if (fa->is_dir != fb->is_dir) return fb->is_dir - fa->is_dir;
    return strcasecmp(fa->name, fb->name);
}

static void browser_load(const char *path) {
    file_browser *b = &E.browser;
    char resolved[PATH_MAX];
    char parent[PATH_MAX];
    browser_resolve_path(path, resolved, sizeof(resolved));
    browser_parent_path(resolved, parent, sizeof(parent));

    browser_clear(b);
    snprintf(b->cwd, sizeof(b->cwd), "%s", resolved);
    browser_add(b, "..", parent, true);

#ifdef _WIN32
    WIN32_FIND_DATAA fd;
    char pattern[PATH_MAX];
    snprintf(pattern, sizeof(pattern), "%s\\*", resolved);
    HANDLE hFind = FindFirstFileA(pattern, &fd);
    if (hFind == INVALID_HANDLE_VALUE) {
        editor_set_status("browse failed");
        return;
    }
    do {
        if (strcmp(fd.cFileName, ".") == 0 || strcmp(fd.cFileName, "..") == 0) continue;
        char full[PATH_MAX];
        snprintf(full, sizeof(full), "%s\\%s", resolved, fd.cFileName);
        browser_add(b, fd.cFileName, full, (fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0);
    } while (FindNextFileA(hFind, &fd));
    FindClose(hFind);
#else
    DIR *dir = opendir(resolved);
    if (!dir) {
        editor_set_status("browse failed: %s", strerror(errno));
        return;
    }
    struct dirent *entry;
    while ((entry = readdir(dir)) != NULL) {
        if (strcmp(entry->d_name, ".") == 0 || strcmp(entry->d_name, "..") == 0) continue;
        char full[PATH_MAX];
        snprintf(full, sizeof(full), "%s/%s", resolved, entry->d_name);
        struct stat st;
        if (stat(full, &st) == -1) continue;
        browser_add(b, entry->d_name, full, S_ISDIR(st.st_mode));
    }
    closedir(dir);
#endif
    if (b->count > 1) qsort(&b->items[1], (size_t)(b->count - 1), sizeof(file_entry), file_entry_cmp);
    b->selected = 0;
    b->scroll = 0;
}

static void browser_open_selected(void) {
    file_browser *b = &E.browser;
    if (b->selected < 0 || b->selected >= b->count) return;
    file_entry *item = &b->items[b->selected];
    if (strcmp(item->name, "..") == 0) {
        browser_load(item->path);
        return;
    }

    if (item->is_dir) {
        browser_load(item->path);
    } else {
        editor_open_file(item->path);
        E.browser_open = false;
    }
}

static void editor_scroll(void) {
    if (E.cy < E.rowoff) E.rowoff = E.cy;
    if (E.cy >= E.rowoff + E.screenrows) E.rowoff = E.cy - E.screenrows + 1;
    if (E.cx < E.coloff) E.coloff = E.cx;
    if (E.cx >= E.coloff + E.screencols) E.coloff = E.cx - E.screencols + 1;
}

static void draw_browser(append_buffer *ab, int width) {
    file_browser *b = &E.browser;
    for (int y = 0; y < E.screenrows; y++) {
        int idx = y + b->scroll;
        char line[PATH_MAX + 32];
        char posbuf[32];
        snprintf(posbuf, sizeof(posbuf), "\x1b[%d;%dH", y + 1, 1);
        ab_append(ab, posbuf, strlen(posbuf));
        ab_append(ab, "\x1b[K", 3);
        if (idx < b->count) {
            file_entry *item = &b->items[idx];
            if (idx == b->selected) ab_append(ab, "\x1b[7m", 4);
            snprintf(line, sizeof(line), "%s %-*.*s",
                browser_icon(item),
                width - 5, width - 5, item->name);
            ab_append(ab, line, strlen(line));
            ab_append(ab, "\x1b[0m", 4);
        } else {
            snprintf(line, sizeof(line), "%-*s", width, "");
            ab_append(ab, line, strlen(line));
        }
    }
}

static void editor_draw_status_bar(append_buffer *ab) {
    char status[256];
    char right[128];
    int len = snprintf(status, sizeof(status), " %.20s%s | %s | %s ",
        E.filename[0] ? E.filename : "[No File]",
        E.dirty ? "*" : "",
        E.input_mode ? "INPUT" : "NAV",
        E.browser_open ? "FILES" : "EDITOR");
    int rlen = snprintf(right, sizeof(right), " %d:%d ", E.cy + 1, E.cx + 1);
    if (len > E.screencols) len = E.screencols;
    ab_append(ab, "\x1b[7m", 4);
    ab_append(ab, status, (size_t)len);
    while (len < E.screencols) {
        if (E.screencols - len == rlen) {
            ab_append(ab, right, (size_t)rlen);
            break;
        }
        ab_append(ab, " ", 1);
        len++;
    }
    ab_append(ab, "\x1b[0m", 4);
    ab_append(ab, "\r\n", 2);
}

static void editor_draw_message_bar(append_buffer *ab) {
    ab_append(ab, "\x1b[K", 3);
    int msglen = (int)strlen(E.statusmsg);
    if (msglen > E.screencols) msglen = E.screencols;
    if (msglen && time(NULL) - E.status_time < 5) ab_append(ab, E.statusmsg, (size_t)msglen);
}

static void editor_refresh_screen(void) {
    editor_scroll();
    append_buffer ab = {0};
    ab_append(&ab, "\x1b[?25l", 6);
    ab_append(&ab, "\x1b[H", 3);

    int browser_width = E.browser_open ? (E.screencols / 3) : 0;
    if (E.browser_open) draw_browser(&ab, browser_width);

    for (int y = 0; y < E.screenrows; y++) {
        int editor_col = browser_width + 1;
        char movebuf[32];
        snprintf(movebuf, sizeof(movebuf), "\x1b[%d;%dH", y + 1, editor_col);
        ab_append(&ab, movebuf, strlen(movebuf));
        ab_append(&ab, "\x1b[K", 3);
        int filerow = y + E.rowoff;
        if (filerow >= E.numrows) {
            ab_append(&ab, "~", 1);
        } else {
            erow *row = &E.row[filerow];
            int width = E.screencols - browser_width - 1;
            int len = row->size - E.coloff;
            if (len < 0) len = 0;
            if (len > width) len = width;
            if (len > 0) editor_append_highlighted_text(&ab, &row->chars[E.coloff], len);
        }
        ab_append(&ab, "\x1b[0m", 4);
    }

    char statuspos[32];
    snprintf(statuspos, sizeof(statuspos), "\x1b[%d;1H", E.screenrows + 1);
    ab_append(&ab, statuspos, strlen(statuspos));
    editor_draw_status_bar(&ab);
    editor_draw_message_bar(&ab);

    int cx = E.cx - E.coloff + 1 + (E.browser_open ? (E.screencols / 3) : 0);
    int cy = E.cy - E.rowoff + 1;
    if (E.browser_open && !E.input_mode) {
        cx = 1;
        cy = E.browser.selected - E.browser.scroll + 1;
    }
    if (cy < 1) cy = 1;
    if (cy > E.screenrows) cy = E.screenrows;
    char buf[32];
    snprintf(buf, sizeof(buf), "\x1b[%d;%dH", cy, cx);
    ab_append(&ab, buf, strlen(buf));
    ab_append(&ab, "\x1b[?25h", 6);

    fwrite(ab.buf, 1, ab.len, stdout);
    fflush(stdout);
    ab_free(&ab);
}

static void editor_move_cursor(int key) {
    erow *row = (E.cy >= E.numrows) ? NULL : &E.row[E.cy];
    switch (key) {
        case ARROW_LEFT:
            if (E.cx != 0) E.cx--;
            else if (E.cy > 0) {
                E.cy--;
                E.cx = E.row[E.cy].size;
            }
            break;
        case ARROW_RIGHT:
            if (row && E.cx < row->size) E.cx++;
            else if (row && E.cx == row->size && E.cy + 1 < E.numrows) {
                E.cy++;
                E.cx = 0;
            }
            break;
        case ARROW_UP:
            if (E.cy != 0) E.cy--;
            break;
        case ARROW_DOWN:
            if (E.cy < E.numrows) E.cy++;
            break;
    }
    row = (E.cy >= E.numrows) ? NULL : &E.row[E.cy];
    int rowlen = row ? row->size : 0;
    if (E.cx > rowlen) E.cx = rowlen;
}

static void browser_move(int key) {
    file_browser *b = &E.browser;
    if (key == ARROW_UP && b->selected > 0) b->selected--;
    if (key == ARROW_DOWN && b->selected + 1 < b->count) b->selected++;
    if (b->selected < b->scroll) b->scroll = b->selected;
    if (b->selected >= b->scroll + E.screenrows) b->scroll = b->selected - E.screenrows + 1;
}

static void editor_find_next(void) {
    if (E.search_len == 0) return;
    int start_row = E.last_match_row;
    int start_col = E.last_match_col + 1;
    for (int pass = 0; pass < 2; pass++) {
        for (int i = start_row; i < E.numrows; i++) {
            erow *row = &E.row[i];
            char *match = strstr(row->chars + (i == start_row ? start_col : 0), E.search_query);
            if (match) {
                E.cy = i;
                E.cx = (int)(match - row->chars);
                E.last_match_row = i;
                E.last_match_col = E.cx;
                editor_set_status("found match: %s", E.search_query);
                return;
            }
        }
        start_row = 0;
        start_col = 0;
    }
    editor_set_status("no match: %s", E.search_query);
}

static void editor_prompt_search(void) {
    E.search_len = 0;
    E.search_query[0] = '\0';
    E.last_match_row = E.cy;
    E.last_match_col = E.cx;
    editor_set_status("search: type text, Enter to jump, Esc to cancel");

    while (1) {
        editor_refresh_screen();
        int c = editor_read_key();
        if (c == '\r' || c == '\n') {
            editor_find_next();
            return;
        } else if (c == 27) {
            editor_set_status("search cancelled");
            return;
        } else if (c == DEL_KEY || c == 127 || c == CTRL_KEY('h')) {
            if (E.search_len > 0) E.search_query[--E.search_len] = '\0';
        } else if (!iscntrl(c) && c < 128 && E.search_len + 1 < (int)sizeof(E.search_query)) {
            E.search_query[E.search_len++] = (char)c;
            E.search_query[E.search_len] = '\0';
        }
        editor_set_status("search: %s", E.search_query);
    }
}

static void editor_process_keypress(void) {
    int c = editor_read_key();
    switch (c) {
        case CTRL_KEY('q'):
            editor_set_status("quit");
            E.quit = true;
            break;
        case CTRL_KEY('s'):
            editor_save();
            break;
        case CTRL_KEY('e'):
            E.browser_open = !E.browser_open;
            editor_set_status("file manager %s", E.browser_open ? "open" : "closed");
            break;
        case CTRL_KEY('i'):
            E.input_mode = !E.input_mode;
            editor_set_status("mode: %s", E.input_mode ? "input" : "navigation");
            break;
        case CTRL_KEY('f'):
            editor_prompt_search();
            break;
        case PAGE_UP:
        case PAGE_DOWN: {
            int times = E.screenrows;
            while (times--) editor_move_cursor(c == PAGE_UP ? ARROW_UP : ARROW_DOWN);
        } break;
        case HOME_KEY:
            E.cx = 0;
            break;
        case END_KEY:
            if (E.cy < E.numrows) E.cx = E.row[E.cy].size;
            break;
        case DEL_KEY:
        case CTRL_KEY('h'):
        case 127:
            if (E.input_mode) editor_del_char();
            break;
        case '\r':
        case '\n':
            if (E.browser_open && !E.input_mode) browser_open_selected();
            else if (E.input_mode) editor_insert_newline();
            break;
        case ARROW_UP:
        case ARROW_DOWN:
        case ARROW_LEFT:
        case ARROW_RIGHT:
            if (E.browser_open && !E.input_mode) browser_move(c);
            else editor_move_cursor(c);
            break;
        default:
            if (E.input_mode && !iscntrl(c) && c < 128) editor_insert_char(c);
            break;
    }
}

static void init_editor(void) {
    memset(&E, 0, sizeof(E));
    editor_update_window_size();
    if (!getcwd(E.browser.cwd, sizeof(E.browser.cwd))) snprintf(E.browser.cwd, sizeof(E.browser.cwd), ".");
    browser_load(E.browser.cwd);
    editor_set_status("Ctrl+E files | Ctrl+I input | Ctrl+S save | Ctrl+F search | Ctrl+Q quit");
}

int main(int argc, char *argv[]) {
    enable_raw_mode();
    init_editor();
    if (argc > 1) editor_open_file(argv[1]);

    while (!E.quit) {
        editor_refresh_screen();
        editor_process_keypress();
    }

    printf("\x1b[2J\x1b[H");
    editor_free_rows();
    browser_clear(&E.browser);
    return 0;
}
