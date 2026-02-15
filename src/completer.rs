use std::borrow::Cow;
use std::fs;

use rustyline::completion::{Completer, Pair};
use rustyline::error::ReadlineError;
use rustyline::highlight::Highlighter;
use rustyline::hint::{Hinter, HistoryHinter};
use rustyline::validate::Validator;
use rustyline::{Context, Helper};

use crate::highlighter::RustylineHighlighter;

/// Shell tab-completion helper. Provides:
/// - Command completion (built-ins + executables on $PATH)
/// - File/directory path completion with fuzzy matching
/// - Environment variable completion ($VAR)
/// - Integrated syntax highlighting and history hints
pub struct ShellCompleter {
    builtins: Vec<String>,
    highlighter: RustylineHighlighter,
    hinter: HistoryHinter,
}

impl ShellCompleter {
    pub fn new() -> Self {
        let builtins = vec![
            "cd", "pwd", "echo", "ls", "cat", "clear", "env", "export",
            "unset", "alias", "unalias", "history", "help", "exit", "quit",
        ]
        .into_iter()
        .map(String::from)
        .collect();

        ShellCompleter {
            builtins,
            highlighter: RustylineHighlighter::new(),
            hinter: HistoryHinter {},
        }
    }

    /// Complete a partial command name against built-ins and PATH executables.
    fn complete_command(&self, partial: &str) -> Vec<Pair> {
        let mut matches = Vec::new();

        // Match built-in commands
        for builtin in &self.builtins {
            if self.fuzzy_match(builtin, partial) {
                matches.push(Pair {
                    display: builtin.clone(),
                    replacement: builtin.clone(),
                });
            }
        }

        // Match executables on PATH
        if let Ok(path_var) = std::env::var("PATH") {
            let separator = if cfg!(windows) { ';' } else { ':' };
            for dir in path_var.split(separator) {
                if let Ok(entries) = fs::read_dir(dir) {
                    for entry in entries.filter_map(|e| e.ok()) {
                        let name = entry.file_name().to_string_lossy().to_string();
                        // On Windows, strip common extensions for display
                        let display_name = if cfg!(windows) {
                            name.trim_end_matches(".exe")
                                .trim_end_matches(".cmd")
                                .trim_end_matches(".bat")
                                .to_string()
                        } else {
                            name.clone()
                        };

                        if self.fuzzy_match(&display_name, partial) {
                            matches.push(Pair {
                                display: display_name.clone(),
                                replacement: display_name,
                            });
                        }
                    }
                }
            }
        }

        matches.sort_by(|a, b| a.display.cmp(&b.display));
        matches.dedup_by(|a, b| a.display == b.display);
        matches
    }

    /// Complete a partial file or directory path.
    fn complete_path(&self, partial: &str) -> Vec<Pair> {
        let mut matches = Vec::new();

        // Determine the directory to search and the filename prefix
        let (dir_path, prefix) = if let Some(last_sep) = partial.rfind('/') {
            let dir = &partial[..=last_sep];
            let prefix = &partial[last_sep + 1..];
            (dir.to_string(), prefix.to_string())
        } else if let Some(last_sep) = partial.rfind('\\') {
            let dir = &partial[..=last_sep];
            let prefix = &partial[last_sep + 1..];
            (dir.to_string(), prefix.to_string())
        } else {
            (".".to_string(), partial.to_string())
        };

        // Expand ~ in directory path
        let expanded_dir = if dir_path.starts_with('~') {
            if let Some(home) = dirs::home_dir() {
                if dir_path == "~" || dir_path == "~/" {
                    home.to_string_lossy().to_string() + "/"
                } else {
                    format!("{}/{}", home.display(), &dir_path[2..])
                }
            } else {
                dir_path.clone()
            }
        } else {
            dir_path.clone()
        };

        if let Ok(entries) = fs::read_dir(&expanded_dir) {
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().to_string();
                if self.fuzzy_match(&name, &prefix) {
                    let is_dir = entry.file_type().map_or(false, |ft| ft.is_dir());
                    let full = if dir_path == "." {
                        if is_dir {
                            format!("{}/", name)
                        } else {
                            name.clone()
                        }
                    } else {
                        if is_dir {
                            format!("{}{}/", dir_path, name)
                        } else {
                            format!("{}{}", dir_path, name)
                        }
                    };

                    let display = if is_dir {
                        format!("{}/", name)
                    } else {
                        name.clone()
                    };

                    matches.push(Pair {
                        display,
                        replacement: full,
                    });
                }
            }
        }

        matches.sort_by(|a, b| a.display.cmp(&b.display));
        matches
    }

    /// Complete environment variable names after $.
    fn complete_env_var(&self, partial: &str) -> Vec<Pair> {
        let var_prefix = partial.trim_start_matches('$');
        let mut matches = Vec::new();

        for (key, _) in std::env::vars() {
            if key.to_lowercase().starts_with(&var_prefix.to_lowercase()) {
                matches.push(Pair {
                    display: format!("${}", key),
                    replacement: format!("${}", key),
                });
            }
        }

        matches.sort_by(|a, b| a.display.cmp(&b.display));
        matches
    }

    /// Simple fuzzy matching: the candidate contains all characters of the
    /// pattern in order. Falls back to prefix matching for short patterns.
    fn fuzzy_match(&self, candidate: &str, pattern: &str) -> bool {
        if pattern.is_empty() {
            return true;
        }

        // For very short patterns, require prefix match
        if pattern.len() <= 2 {
            return candidate.to_lowercase().starts_with(&pattern.to_lowercase());
        }

        // Subsequence matching (case-insensitive)
        let candidate_lower = candidate.to_lowercase();
        let pattern_lower = pattern.to_lowercase();
        let mut pattern_chars = pattern_lower.chars();
        let mut current = pattern_chars.next();

        for c in candidate_lower.chars() {
            if let Some(p) = current {
                if c == p {
                    current = pattern_chars.next();
                }
            } else {
                break;
            }
        }

        current.is_none()
    }
}

// ── rustyline trait implementations ─────────────────────────────────

impl Completer for ShellCompleter {
    type Candidate = Pair;

    fn complete(
        &self,
        line: &str,
        pos: usize,
        _ctx: &Context<'_>,
    ) -> Result<(usize, Vec<Pair>), ReadlineError> {
        let line_to_cursor = &line[..pos];

        // Find the start of the current word
        let word_start = line_to_cursor
            .rfind(|c: char| c == ' ' || c == '\t' || c == '|' || c == ';')
            .map_or(0, |i| i + 1);

        let partial = &line_to_cursor[word_start..];

        // Determine what kind of completion to do
        let completions = if partial.starts_with('$') {
            // Environment variable completion
            self.complete_env_var(partial)
        } else if word_start == 0 || line_to_cursor[..word_start].trim().ends_with('|') || line_to_cursor[..word_start].trim().ends_with(';') {
            // Command position: complete commands
            let mut results = self.complete_command(partial);
            // Also offer path completions (for running scripts)
            results.extend(self.complete_path(partial));
            results
        } else {
            // Argument position: complete paths
            self.complete_path(partial)
        };

        Ok((word_start, completions))
    }
}

impl Hinter for ShellCompleter {
    type Hint = String;

    fn hint(&self, line: &str, pos: usize, ctx: &Context<'_>) -> Option<String> {
        // Delegate to history hinter for inline history suggestions
        self.hinter.hint(line, pos, ctx)
    }
}

impl Highlighter for ShellCompleter {
    fn highlight<'l>(&self, line: &'l str, pos: usize) -> Cow<'l, str> {
        self.highlighter.highlight(line, pos)
    }

    fn highlight_char(&self, line: &str, pos: usize, forced: bool) -> bool {
        self.highlighter.highlight_char(line, pos, forced)
    }

    fn highlight_prompt<'b, 's: 'b, 'p: 'b>(
        &'s self,
        prompt: &'p str,
        default: bool,
    ) -> Cow<'b, str> {
        self.highlighter.highlight_prompt(prompt, default)
    }

    fn highlight_hint<'h>(&self, hint: &'h str) -> Cow<'h, str> {
        self.highlighter.highlight_hint(hint)
    }

    fn highlight_candidate<'c>(
        &self,
        candidate: &'c str,
        completion: rustyline::CompletionType,
    ) -> Cow<'c, str> {
        self.highlighter.highlight_candidate(candidate, completion)
    }
}

impl Validator for ShellCompleter {}
impl Helper for ShellCompleter {}
