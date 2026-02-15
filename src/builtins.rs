use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::Path;

use colored::*;

/// All built-in shell commands. These execute in-process without spawning
/// a child, which makes them significantly faster and allows them to
/// modify the shell's own state (working directory, environment, aliases).
pub struct Builtins {
    aliases: HashMap<String, String>,
    /// Ordered list of builtin names for help display
    builtin_names: Vec<&'static str>,
}

impl Builtins {
    pub fn new() -> Self {
        Builtins {
            aliases: HashMap::new(),
            builtin_names: vec![
                "cd", "pwd", "echo", "ls", "cat", "clear", "env", "export",
                "unset", "alias", "unalias", "history", "help", "exit",
            ],
        }
    }

    /// Check whether a command name matches a built-in.
    pub fn is_builtin(&self, name: &str) -> bool {
        self.builtin_names.contains(&name)
    }

    /// Try to resolve a command name as an alias.
    pub fn resolve_alias(&self, name: &str) -> Option<&String> {
        self.aliases.get(name)
    }

    /// Execute a built-in command. Returns the text output (if any).
    pub fn execute(&mut self, name: &str, args: &[String]) -> Result<String, String> {
        match name {
            "cd" => self.builtin_cd(args),
            "pwd" => self.builtin_pwd(),
            "echo" => self.builtin_echo(args),
            "ls" => self.builtin_ls(args),
            "cat" => self.builtin_cat(args),
            "clear" => self.builtin_clear(),
            "env" => self.builtin_env(),
            "export" => self.builtin_export(args),
            "unset" => self.builtin_unset(args),
            "alias" => self.builtin_alias(args),
            "unalias" => self.builtin_unalias(args),
            "history" => self.builtin_history(),
            "help" => self.builtin_help(),
            "exit" => Ok(String::new()), // Handled by the shell loop
            _ => Err(format!("{}: unknown builtin", name)),
        }
    }

    // ── cd ───────────────────────────────────────────────────────────

    fn builtin_cd(&self, args: &[String]) -> Result<String, String> {
        let target = if args.is_empty() {
            dirs::home_dir()
                .ok_or_else(|| "cd: HOME not set".to_string())?
        } else {
            let path_str = &args[0];
            if path_str == "-" {
                // Go to previous directory (OLDPWD)
                let old = env::var("OLDPWD")
                    .map_err(|_| "cd: OLDPWD not set".to_string())?;
                std::path::PathBuf::from(old)
            } else if path_str.starts_with('~') {
                let home = dirs::home_dir()
                    .ok_or_else(|| "cd: HOME not set".to_string())?;
                if path_str == "~" {
                    home
                } else {
                    home.join(&path_str[2..])
                }
            } else {
                std::path::PathBuf::from(path_str)
            }
        };

        // Save current dir as OLDPWD before changing
        if let Ok(current) = env::current_dir() {
            env::set_var("OLDPWD", &current);
        }

        env::set_current_dir(&target)
            .map_err(|e| format!("cd: {}: {}", target.display(), e))?;

        Ok(String::new())
    }

    // ── pwd ──────────────────────────────────────────────────────────

    fn builtin_pwd(&self) -> Result<String, String> {
        let cwd = env::current_dir()
            .map_err(|e| format!("pwd: {}", e))?;
        Ok(format!("{}\n", cwd.display()))
    }

    // ── echo ─────────────────────────────────────────────────────────

    fn builtin_echo(&self, args: &[String]) -> Result<String, String> {
        let mut newline = true;
        let mut start = 0;

        if args.first().map_or(false, |a| a == "-n") {
            newline = false;
            start = 1;
        }

        let text = args[start..].join(" ");
        if newline {
            Ok(format!("{}\n", text))
        } else {
            Ok(text)
        }
    }

    // ── ls ───────────────────────────────────────────────────────────

    fn builtin_ls(&self, args: &[String]) -> Result<String, String> {
        let mut show_hidden = false;
        let mut show_long = false;
        let mut paths: Vec<String> = Vec::new();

        for arg in args {
            if arg.starts_with('-') {
                for ch in arg[1..].chars() {
                    match ch {
                        'a' => show_hidden = true,
                        'l' => show_long = true,
                        _ => {}
                    }
                }
            } else {
                paths.push(arg.clone());
            }
        }

        if paths.is_empty() {
            paths.push(".".to_string());
        }

        let mut output = String::new();

        for path_str in &paths {
            let path = Path::new(path_str);
            if !path.exists() {
                return Err(format!("ls: cannot access '{}': No such file or directory", path_str));
            }

            if paths.len() > 1 {
                output.push_str(&format!("{}:\n", path_str));
            }

            let mut entries: Vec<_> = fs::read_dir(path)
                .map_err(|e| format!("ls: {}: {}", path_str, e))?
                .filter_map(|e| e.ok())
                .collect();

            entries.sort_by_key(|e| e.file_name());

            for entry in &entries {
                let name = entry.file_name().to_string_lossy().to_string();

                // Skip hidden files unless -a
                if !show_hidden && name.starts_with('.') {
                    continue;
                }

                let metadata = entry.metadata().ok();
                let is_dir = metadata.as_ref().map_or(false, |m| m.is_dir());
                let is_symlink = entry.file_type().map_or(false, |ft| ft.is_symlink());

                if show_long {
                    let size = metadata.as_ref().map_or(0, |m| m.len());
                    let kind = if is_dir { "d" } else if is_symlink { "l" } else { "-" };
                    let colored_name = self.colorize_filename(&name, is_dir, is_symlink);
                    output.push_str(&format!(
                        "{} {:>10}  {}\n",
                        kind, size, colored_name
                    ));
                } else {
                    let colored_name = self.colorize_filename(&name, is_dir, is_symlink);
                    output.push_str(&format!("{}  ", colored_name));
                }
            }

            if !show_long && !entries.is_empty() {
                output.push('\n');
            }
        }

        Ok(output)
    }

    /// Apply ANSI colors to filenames based on type.
    fn colorize_filename(&self, name: &str, is_dir: bool, is_symlink: bool) -> String {
        if is_dir {
            name.blue().bold().to_string()
        } else if is_symlink {
            name.cyan().to_string()
        } else if name.ends_with(".rs") || name.ends_with(".py") || name.ends_with(".sh") {
            name.green().to_string()
        } else if name.ends_with(".toml") || name.ends_with(".json") || name.ends_with(".yaml") {
            name.yellow().to_string()
        } else if name.starts_with('.') {
            name.dimmed().to_string()
        } else {
            name.to_string()
        }
    }

    // ── cat ──────────────────────────────────────────────────────────

    fn builtin_cat(&self, args: &[String]) -> Result<String, String> {
        if args.is_empty() {
            return Err("cat: missing file operand".to_string());
        }

        let mut output = String::new();
        for path in args {
            let content = fs::read_to_string(path)
                .map_err(|e| format!("cat: {}: {}", path, e))?;
            output.push_str(&content);
        }
        Ok(output)
    }

    // ── clear ────────────────────────────────────────────────────────

    fn builtin_clear(&self) -> Result<String, String> {
        // ANSI escape: clear screen and move cursor to top-left
        Ok("\x1b[2J\x1b[H".to_string())
    }

    // ── env ──────────────────────────────────────────────────────────

    fn builtin_env(&self) -> Result<String, String> {
        let mut output = String::new();
        let mut vars: Vec<(String, String)> = env::vars().collect();
        vars.sort_by(|a, b| a.0.cmp(&b.0));
        for (key, value) in vars {
            output.push_str(&format!("{}={}\n", key, value));
        }
        Ok(output)
    }

    // ── export ───────────────────────────────────────────────────────

    fn builtin_export(&self, args: &[String]) -> Result<String, String> {
        if args.is_empty() {
            return self.builtin_env();
        }

        for arg in args {
            if let Some(eq_pos) = arg.find('=') {
                let key = &arg[..eq_pos];
                let value = &arg[eq_pos + 1..];
                // Strip surrounding quotes if present
                let value = value.trim_matches('"').trim_matches('\'');
                env::set_var(key, value);
            } else {
                // export VAR with no = just ensures it's exported (already is in Rust)
            }
        }
        Ok(String::new())
    }

    // ── unset ────────────────────────────────────────────────────────

    fn builtin_unset(&self, args: &[String]) -> Result<String, String> {
        for var in args {
            env::remove_var(var);
        }
        Ok(String::new())
    }

    // ── alias / unalias ──────────────────────────────────────────────

    fn builtin_alias(&mut self, args: &[String]) -> Result<String, String> {
        if args.is_empty() {
            // List all aliases
            let mut output = String::new();
            let mut aliases: Vec<(&String, &String)> = self.aliases.iter().collect();
            aliases.sort_by_key(|(k, _)| k.clone());
            for (name, value) in aliases {
                output.push_str(&format!("alias {}='{}'\n", name, value));
            }
            return Ok(output);
        }

        for arg in args {
            if let Some(eq_pos) = arg.find('=') {
                let name = arg[..eq_pos].to_string();
                let value = arg[eq_pos + 1..].trim_matches('"').trim_matches('\'').to_string();
                self.aliases.insert(name, value);
            } else {
                // Show specific alias
                if let Some(value) = self.aliases.get(arg) {
                    return Ok(format!("alias {}='{}'\n", arg, value));
                } else {
                    return Err(format!("alias: {}: not found", arg));
                }
            }
        }
        Ok(String::new())
    }

    fn builtin_unalias(&mut self, args: &[String]) -> Result<String, String> {
        for name in args {
            if name == "-a" {
                self.aliases.clear();
                return Ok(String::new());
            }
            if self.aliases.remove(name).is_none() {
                return Err(format!("unalias: {}: not found", name));
            }
        }
        Ok(String::new())
    }

    // ── history ──────────────────────────────────────────────────────

    fn builtin_history(&self) -> Result<String, String> {
        // Read from the history file
        let history_path = dirs::home_dir()
            .map(|h| h.join(".rustshell_history"))
            .unwrap_or_default();

        if history_path.exists() {
            let content = fs::read_to_string(&history_path)
                .map_err(|e| format!("history: {}", e))?;
            let mut output = String::new();
            for (i, line) in content.lines().enumerate() {
                output.push_str(&format!("  {:5}  {}\n", i + 1, line));
            }
            Ok(output)
        } else {
            Ok(String::new())
        }
    }

    // ── help ─────────────────────────────────────────────────────────

    fn builtin_help(&self) -> Result<String, String> {
        let mut output = String::new();
        output.push_str(&format!("{}\n", "RustShell v1.0.0 -- Built-in Commands".bold()));
        output.push_str(&format!("{}\n\n", "=".repeat(45).dimmed()));

        let commands = vec![
            ("cd [dir]", "Change the working directory"),
            ("pwd", "Print the current working directory"),
            ("echo [args...]", "Display a line of text"),
            ("ls [-al] [path...]", "List directory contents (colored)"),
            ("cat <file...>", "Concatenate and display file contents"),
            ("clear", "Clear the terminal screen"),
            ("env", "Print all environment variables"),
            ("export KEY=VALUE", "Set an environment variable"),
            ("unset VAR", "Remove an environment variable"),
            ("alias [name=value]", "Define or list aliases"),
            ("unalias <name>", "Remove an alias"),
            ("history", "Show command history"),
            ("help", "Show this help message"),
            ("exit / quit", "Exit the shell"),
        ];

        for (cmd, desc) in commands {
            output.push_str(&format!("  {:<24} {}\n", cmd.green(), desc));
        }

        output.push_str(&format!("\n{}\n", "Operators".bold()));
        output.push_str(&format!("{}\n", "-".repeat(45).dimmed()));
        output.push_str("  cmd1 | cmd2       Pipe stdout to next command\n");
        output.push_str("  cmd > file        Redirect stdout to file\n");
        output.push_str("  cmd >> file       Append stdout to file\n");
        output.push_str("  cmd < file        Redirect file to stdin\n");
        output.push_str("  cmd &             Run command in background\n");
        output.push_str("  cmd1 ; cmd2       Run commands sequentially\n");

        Ok(output)
    }
}
