use rustyline::highlight::Highlighter;
use std::borrow::Cow;

/// Keywords that get highlighted as shell builtins/control flow.
const SHELL_KEYWORDS: &[&str] = &[
    "if", "then", "else", "elif", "fi", "for", "while", "do", "done",
    "case", "esac", "in", "function", "return", "local", "select",
    "until", "cd", "pwd", "echo", "ls", "cat", "clear", "env",
    "export", "unset", "alias", "unalias", "history", "help", "exit",
];

/// Operators and special characters that get their own color.
const OPERATORS: &[char] = &['|', '>', '<', '&', ';'];

/// Provides real-time syntax highlighting for command input.
/// Built-in commands, strings, variables, operators, and comments
/// are colored differently to improve readability.
pub struct ShellHighlighter;

impl ShellHighlighter {
    pub fn new() -> Self {
        ShellHighlighter
    }

    /// Highlight a line of input, returning an ANSI-colored string.
    pub fn highlight_line<'a>(&self, line: &'a str) -> Cow<'a, str> {
        if line.is_empty() {
            return Cow::Borrowed(line);
        }

        let mut result = String::with_capacity(line.len() * 2);
        let mut chars = line.chars().peekable();
        let mut is_first_word = true;
        let mut current_word = String::new();

        while let Some(&ch) = chars.peek() {
            match ch {
                // Strings in double quotes
                '"' => {
                    self.flush_word(&mut current_word, &mut result, is_first_word);
                    is_first_word = false;

                    let mut s = String::new();
                    s.push(chars.next().unwrap()); // opening "
                    while let Some(&c) = chars.peek() {
                        s.push(chars.next().unwrap());
                        if c == '"' {
                            break;
                        }
                    }
                    result.push_str(&format!("\x1b[33m{}\x1b[0m", s)); // yellow
                }

                // Strings in single quotes
                '\'' => {
                    self.flush_word(&mut current_word, &mut result, is_first_word);
                    is_first_word = false;

                    let mut s = String::new();
                    s.push(chars.next().unwrap());
                    while let Some(&c) = chars.peek() {
                        s.push(chars.next().unwrap());
                        if c == '\'' {
                            break;
                        }
                    }
                    result.push_str(&format!("\x1b[33m{}\x1b[0m", s)); // yellow
                }

                // Environment variables
                '$' => {
                    self.flush_word(&mut current_word, &mut result, is_first_word);
                    is_first_word = false;

                    let mut var = String::new();
                    var.push(chars.next().unwrap()); // $
                    while let Some(&c) = chars.peek() {
                        if c.is_alphanumeric() || c == '_' {
                            var.push(chars.next().unwrap());
                        } else {
                            break;
                        }
                    }
                    result.push_str(&format!("\x1b[36m{}\x1b[0m", var)); // cyan
                }

                // Comments
                '#' => {
                    self.flush_word(&mut current_word, &mut result, is_first_word);
                    let mut comment = String::new();
                    while let Some(c) = chars.next() {
                        comment.push(c);
                    }
                    result.push_str(&format!("\x1b[90m{}\x1b[0m", comment)); // gray
                }

                // Operators
                c if OPERATORS.contains(&c) => {
                    self.flush_word(&mut current_word, &mut result, is_first_word);
                    is_first_word = true; // next word after pipe is a command
                    let op = chars.next().unwrap();

                    // Check for >> operator
                    if op == '>' && chars.peek() == Some(&'>') {
                        let op2 = chars.next().unwrap();
                        result.push_str(&format!("\x1b[35m{}{}\x1b[0m", op, op2)); // magenta
                    } else {
                        result.push_str(&format!("\x1b[35m{}\x1b[0m", op)); // magenta
                    }
                }

                // Whitespace
                ' ' | '\t' => {
                    self.flush_word(&mut current_word, &mut result, is_first_word);
                    if !current_word.is_empty() {
                        is_first_word = false;
                    }
                    result.push(chars.next().unwrap());
                    // After flushing a word followed by space, next word isn't the first
                    // unless we just saw a pipe
                }

                // Regular characters: accumulate into current word
                _ => {
                    current_word.push(chars.next().unwrap());
                }
            }
        }

        // Flush remaining word
        self.flush_word(&mut current_word, &mut result, is_first_word);

        Cow::Owned(result)
    }

    /// Flush the accumulated word into the result with appropriate coloring.
    fn flush_word(&self, word: &mut String, result: &mut String, is_command: bool) {
        if word.is_empty() {
            return;
        }

        if is_command {
            // Color based on whether it's a known keyword
            if SHELL_KEYWORDS.contains(&word.as_str()) {
                result.push_str(&format!("\x1b[32;1m{}\x1b[0m", word)); // bold green
            } else {
                result.push_str(&format!("\x1b[1m{}\x1b[0m", word)); // bold white
            }
        } else if word.starts_with('-') {
            // Flags
            result.push_str(&format!("\x1b[34m{}\x1b[0m", word)); // blue
        } else if word.contains('/') || word.contains('.') {
            // Paths and filenames
            result.push_str(&format!("\x1b[4m{}\x1b[0m", word)); // underlined
        } else if word.parse::<f64>().is_ok() {
            // Numbers
            result.push_str(&format!("\x1b[31m{}\x1b[0m", word)); // red
        } else {
            result.push_str(word);
        }

        word.clear();
    }
}

/// Implement the rustyline Highlighter trait so it can be used
/// as part of the Helper. The actual highlighting is delegated
/// to ShellHighlighter.
pub struct RustylineHighlighter {
    inner: ShellHighlighter,
}

impl RustylineHighlighter {
    pub fn new() -> Self {
        RustylineHighlighter {
            inner: ShellHighlighter::new(),
        }
    }
}

impl Highlighter for RustylineHighlighter {
    fn highlight<'l>(&self, line: &'l str, _pos: usize) -> Cow<'l, str> {
        self.inner.highlight_line(line)
    }

    fn highlight_char(&self, _line: &str, _pos: usize, _forced: bool) -> bool {
        // Return true to force re-highlighting on every keystroke
        true
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        _default: bool,
    ) -> Cow<'b, str> {
        Cow::Borrowed(prompt)
    }

    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        Cow::Owned(format!("\x1b[90m{}\x1b[0m", hint))
    }

    fn highlight_candidate<'c>(
        &self,
        candidate: &'c str,
        _completion: rustyline::CompletionType,
    ) -> Cow<'c, str> {
        Cow::Borrowed(candidate)
    }
}
