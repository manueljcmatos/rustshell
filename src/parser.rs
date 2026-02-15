/// Represents a parsed shell command with its arguments, redirections,
/// optional pipe target, and background flag.
#[derive(Debug, Clone)]
pub struct Command {
    pub name: String,
    pub args: Vec<String>,
    pub stdin_redirect: Option<String>,
    pub stdout_redirect: Option<Redirect>,
    pub pipe_to: Option<Box<Command>>,
    pub background: bool,
}

/// Output redirection target: a file path and whether to append.
#[derive(Debug, Clone)]
pub struct Redirect {
    pub file: String,
    pub append: bool,
}

/// The command-line parser. Handles:
/// - Pipe chains (`cmd1 | cmd2 | cmd3`)
/// - Output redirect (`>`, `>>`)
/// - Input redirect (`<`)
/// - Background execution (`&`)
/// - Quoted strings (single and double quotes)
/// - Environment variable expansion (`$VAR`)
/// - Home directory expansion (`~`)
/// - Semicolon-separated commands (`cmd1 ; cmd2`)
pub struct Parser;

impl Parser {
    /// Parse an input line into a vector of commands.
    /// Semicolons produce separate commands; pipes produce chained commands.
    pub fn parse(input: &str) -> Vec<Command> {
        let mut commands = Vec::new();

        // Split on semicolons for multiple independent commands
        let statements: Vec<&str> = Self::split_on_semicolons(input);

        for statement in statements {
            let statement = statement.trim();
            if statement.is_empty() {
                continue;
            }

            // Handle pipe chains: split by | and build a linked command chain
            let pipe_segments: Vec<&str> = Self::split_on_pipes(statement);

            if pipe_segments.is_empty() {
                continue;
            }

            // Build the pipeline from right to left so each command points to the next
            let mut chained: Option<Command> = None;

            for segment in pipe_segments.iter().rev() {
                let segment = segment.trim();
                if segment.is_empty() {
                    continue;
                }

                let mut cmd = Self::parse_single(segment);

                if let Some(next) = chained.take() {
                    cmd.pipe_to = Some(Box::new(next));
                }

                chained = Some(cmd);
            }

            if let Some(cmd) = chained {
                commands.push(cmd);
            }
        }

        commands
    }

    /// Split input on unquoted semicolons.
    fn split_on_semicolons(input: &str) -> Vec<&str> {
        let mut parts = Vec::new();
        let mut start = 0;
        let mut in_single = false;
        let mut in_double = false;

        for (i, ch) in input.char_indices() {
            match ch {
                '\'' if !in_double => in_single = !in_single,
                '"' if !in_single => in_double = !in_double,
                ';' if !in_single && !in_double => {
                    parts.push(&input[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        parts.push(&input[start..]);
        parts
    }

    /// Split input on unquoted pipe characters.
    fn split_on_pipes(input: &str) -> Vec<&str> {
        let mut parts = Vec::new();
        let mut start = 0;
        let mut in_single = false;
        let mut in_double = false;

        for (i, ch) in input.char_indices() {
            match ch {
                '\'' if !in_double => in_single = !in_single,
                '"' if !in_single => in_double = !in_double,
                '|' if !in_single && !in_double => {
                    parts.push(&input[start..i]);
                    start = i + 1;
                }
                _ => {}
            }
        }
        parts.push(&input[start..]);
        parts
    }

    /// Parse a single command segment (no pipes or semicolons) into a Command.
    fn parse_single(input: &str) -> Command {
        let tokens = Self::tokenize(input);

        let mut cmd = Command {
            name: String::new(),
            args: Vec::new(),
            stdin_redirect: None,
            stdout_redirect: None,
            pipe_to: None,
            background: false,
        };

        if tokens.is_empty() {
            return cmd;
        }

        let mut tokens = tokens;

        // Check for trailing `&` (background execution)
        if tokens.last().map_or(false, |t| t == "&") {
            cmd.background = true;
            tokens.pop();
        }

        // Separate redirections from regular arguments
        let mut filtered: Vec<String> = Vec::new();
        let mut i = 0;

        while i < tokens.len() {
            match tokens[i].as_str() {
                ">>" if i + 1 < tokens.len() => {
                    cmd.stdout_redirect = Some(Redirect {
                        file: Self::expand_vars(&tokens[i + 1]),
                        append: true,
                    });
                    i += 2;
                }
                ">" if i + 1 < tokens.len() => {
                    cmd.stdout_redirect = Some(Redirect {
                        file: Self::expand_vars(&tokens[i + 1]),
                        append: false,
                    });
                    i += 2;
                }
                "<" if i + 1 < tokens.len() => {
                    cmd.stdin_redirect = Some(Self::expand_vars(&tokens[i + 1]));
                    i += 2;
                }
                _ => {
                    filtered.push(tokens[i].clone());
                    i += 1;
                }
            }
        }

        // First token is the command name, rest are arguments
        if let Some(name) = filtered.first() {
            cmd.name = Self::expand_vars(name);
            cmd.args = filtered[1..]
                .iter()
                .map(|a| Self::expand_vars(a))
                .collect();
        }

        cmd
    }

    /// Tokenize an input string, respecting single and double quotes.
    /// Quotes are stripped from the resulting tokens.
    fn tokenize(input: &str) -> Vec<String> {
        let mut tokens = Vec::new();
        let mut current = String::new();
        let mut in_quotes = false;
        let mut quote_char = ' ';

        for ch in input.chars() {
            match ch {
                '\'' | '"' if !in_quotes => {
                    in_quotes = true;
                    quote_char = ch;
                    // Don't push the quote character itself
                }
                c if c == quote_char && in_quotes => {
                    in_quotes = false;
                    // Don't push the closing quote
                }
                ' ' | '\t' if !in_quotes => {
                    if !current.is_empty() {
                        tokens.push(current.clone());
                        current.clear();
                    }
                }
                _ => {
                    current.push(ch);
                }
            }
        }

        if !current.is_empty() {
            tokens.push(current);
        }

        tokens
    }

    /// Expand environment variables ($VAR) and tilde (~) in a token.
    fn expand_vars(input: &str) -> String {
        let mut result = input.to_string();

        // Expand $VAR references
        if result.contains('$') {
            let mut expanded = String::new();
            let mut chars = result.chars().peekable();

            while let Some(ch) = chars.next() {
                if ch == '$' {
                    let mut var_name = String::new();
                    while let Some(&c) = chars.peek() {
                        if c.is_alphanumeric() || c == '_' {
                            var_name.push(c);
                            chars.next();
                        } else {
                            break;
                        }
                    }
                    if !var_name.is_empty() {
                        if let Ok(val) = std::env::var(&var_name) {
                            expanded.push_str(&val);
                        } else {
                            // Keep the original $VAR if not found
                            expanded.push('$');
                            expanded.push_str(&var_name);
                        }
                    } else {
                        expanded.push('$');
                    }
                } else {
                    expanded.push(ch);
                }
            }
            result = expanded;
        }

        // Expand ~ to home directory
        if result == "~" {
            if let Some(home) = dirs::home_dir() {
                return home.to_string_lossy().to_string();
            }
        }
        if result.starts_with("~/") {
            if let Some(home) = dirs::home_dir() {
                result = format!("{}{}", home.to_string_lossy(), &result[1..]);
            }
        }

        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_command() {
        let cmds = Parser::parse("ls -la");
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].name, "ls");
        assert_eq!(cmds[0].args, vec!["-la"]);
    }

    #[test]
    fn test_pipe() {
        let cmds = Parser::parse("ls | grep foo");
        assert_eq!(cmds.len(), 1);
        assert_eq!(cmds[0].name, "ls");
        assert!(cmds[0].pipe_to.is_some());
        let next = cmds[0].pipe_to.as_ref().unwrap();
        assert_eq!(next.name, "grep");
        assert_eq!(next.args, vec!["foo"]);
    }

    #[test]
    fn test_redirect() {
        let cmds = Parser::parse("echo hello > out.txt");
        assert_eq!(cmds[0].name, "echo");
        assert!(cmds[0].stdout_redirect.is_some());
        let r = cmds[0].stdout_redirect.as_ref().unwrap();
        assert_eq!(r.file, "out.txt");
        assert!(!r.append);
    }

    #[test]
    fn test_append_redirect() {
        let cmds = Parser::parse("echo world >> out.txt");
        let r = cmds[0].stdout_redirect.as_ref().unwrap();
        assert_eq!(r.file, "out.txt");
        assert!(r.append);
    }

    #[test]
    fn test_semicolon() {
        let cmds = Parser::parse("echo a ; echo b");
        assert_eq!(cmds.len(), 2);
        assert_eq!(cmds[0].name, "echo");
        assert_eq!(cmds[1].name, "echo");
    }

    #[test]
    fn test_quoted_string() {
        let cmds = Parser::parse(r#"echo "hello world""#);
        assert_eq!(cmds[0].args, vec!["hello world"]);
    }

    #[test]
    fn test_background() {
        let cmds = Parser::parse("sleep 10 &");
        assert!(cmds[0].background);
    }
}
