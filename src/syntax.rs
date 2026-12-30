//! Basic syntax highlighting for C-like and shell-like files.

use crate::buffer::Highlight;

const C_KEYWORDS: &[&str] = &[
    "break", "case", "char", "const", "continue", "default", "do", "double", "else", "enum",
    "extern", "float", "for", "goto", "if", "inline", "int", "long", "return", "short", "signed",
    "sizeof", "static", "struct", "switch", "typedef", "union", "unsigned", "void", "volatile",
    "while",
];

const SHELL_KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "in", "while", "do", "done", "case", "esac",
    "function", "return", "local", "export",
];

pub fn is_c_keyword(word: &str) -> bool {
    C_KEYWORDS.contains(&word)
}

pub fn is_shell_keyword(word: &str) -> bool {
    SHELL_KEYWORDS.contains(&word)
}

pub fn classify_path(path: &str) -> SyntaxKind {
    let ext = std::path::Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    match ext {
        "c" | "h" | "cpp" | "cc" | "hpp" | "rs" => SyntaxKind::C,
        "sh" | "bash" | "zsh" | "" if path.ends_with("rc") => SyntaxKind::Shell,
        _ => SyntaxKind::Plain,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntaxKind {
    C,
    Shell,
    Plain,
}

/// Produce one `Highlight` per character for a line of text.
pub fn highlight_line(line: &str, kind: SyntaxKind) -> Vec<Highlight> {
    let chars: Vec<char> = line.chars().collect();
    let mut hl = vec![Highlight::Normal; chars.len()];
    let mut i = 0;
    while i < chars.len() {
        // Shell line comment.
        if kind == SyntaxKind::Shell && chars[i] == '#' && (i == 0 || chars[i - 1].is_whitespace())
        {
            for cell in &mut hl[i..] {
                *cell = Highlight::Comment;
            }
            break;
        }
        // C line comment.
        if chars[i] == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            for cell in &mut hl[i..] {
                *cell = Highlight::Comment;
            }
            break;
        }
        // C block comment /* ... */
        if chars[i] == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let mut j = i;
            while j < chars.len() {
                hl[j] = Highlight::Comment;
                if chars[j] == '*' && j + 1 < chars.len() && chars[j + 1] == '/' {
                    hl[j + 1] = Highlight::Comment;
                    i = j + 2;
                    break;
                }
                j += 1;
            }
            if j >= chars.len() {
                i = chars.len();
            }
            continue;
        }
        // String literal "..." with escapes.
        if chars[i] == '"' {
            let mut j = i + 1;
            while j < chars.len() {
                hl[j] = Highlight::String_;
                if chars[j] == '\\' && j + 1 < chars.len() {
                    j += 2;
                    continue;
                }
                if chars[j] == '"' {
                    break;
                }
                j += 1;
            }
            if j < chars.len() {
                hl[j] = Highlight::String_;
            }
            i = j + 1;
            continue;
        }
        // Number.
        if chars[i].is_ascii_digit() {
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_digit() || chars[j] == '.') {
                j += 1;
            }
            for cell in &mut hl[i..j] {
                *cell = Highlight::Number;
            }
            i = j;
            continue;
        }
        // Keyword / identifier.
        if chars[i].is_alphabetic() || chars[i] == '_' {
            let mut j = i;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            let kw = match kind {
                SyntaxKind::C => is_c_keyword(&word),
                SyntaxKind::Shell => is_shell_keyword(&word),
                SyntaxKind::Plain => false,
            };
            if kw {
                for cell in &mut hl[i..j] {
                    *cell = Highlight::Keyword;
                }
            }
            i = j;
            continue;
        }
        i += 1;
    }
    hl
}

impl Highlight {
    pub fn color(self) -> ratatui::style::Color {
        match self {
            Highlight::Normal => ratatui::style::Color::Rgb(201, 209, 217),
            Highlight::Comment => ratatui::style::Color::Rgb(128, 134, 141),
            Highlight::String_ => ratatui::style::Color::Rgb(152, 223, 138),
            Highlight::Number => ratatui::style::Color::Rgb(211, 134, 155),
            Highlight::Keyword => ratatui::style::Color::Rgb(111, 166, 225),
            Highlight::Match => ratatui::style::Color::Rgb(240, 200, 80),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_comment_and_keyword() {
        let hl = highlight_line("int x = 5; /* c */", SyntaxKind::C);
        assert_eq!(hl.len(), "int x = 5; /* c */".chars().count());
        assert_eq!(hl[0], Highlight::Keyword); // int
        assert_eq!(hl[4], Highlight::Normal); // x
        assert_eq!(hl[7], Highlight::Number); // 5
    }

    #[test]
    fn highlights_string() {
        let hl = highlight_line(r#"s = "hi";"#, SyntaxKind::C);
        let s = r#"s = "hi";"#;
        assert_eq!(hl.len(), s.chars().count());
        assert_eq!(hl[5], Highlight::String_);
        assert_eq!(hl[6], Highlight::String_);
        assert_eq!(hl[7], Highlight::String_);
    }
}
