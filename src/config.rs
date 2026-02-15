use serde::Deserialize;

/// Shell configuration loaded from `~/.config/rustshell/config.toml`.
/// Falls back to sensible defaults if the file is missing or malformed.
#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct ShellConfig {
    /// Prompt format string. Supported tokens: {user}, {host}, {cwd}, {time}
    pub prompt_format: String,

    /// Maximum number of history entries to persist
    pub history_size: usize,

    /// Enable real-time syntax highlighting
    pub syntax_highlighting: bool,

    /// Enable tab-completion
    pub tab_completion: bool,

    /// Custom PATH additions (prepended to $PATH)
    pub extra_paths: Vec<String>,

    /// Default editor for commands that need one
    pub editor: String,
}

impl Default for ShellConfig {
    fn default() -> Self {
        ShellConfig {
            prompt_format: "{user}@{host} {cwd} > ".to_string(),
            history_size: 10_000,
            syntax_highlighting: true,
            tab_completion: true,
            extra_paths: Vec::new(),
            editor: "vim".to_string(),
        }
    }
}

impl ShellConfig {
    /// Load configuration from the standard config path.
    /// Returns defaults if the file does not exist or cannot be parsed.
    pub fn load() -> Self {
        let config_path = dirs::home_dir()
            .map(|h| h.join(".config").join("rustshell").join("config.toml"));

        if let Some(path) = config_path {
            if path.exists() {
                if let Ok(content) = std::fs::read_to_string(&path) {
                    match toml::from_str::<ShellConfig>(&content) {
                        Ok(config) => return config,
                        Err(e) => {
                            eprintln!(
                                "\x1b[33mwarning: failed to parse config ({}): {}\x1b[0m",
                                path.display(),
                                e
                            );
                        }
                    }
                }
            }
        }

        ShellConfig::default()
    }

    /// Apply extra_paths to the system PATH environment variable.
    pub fn apply_extra_paths(&self) {
        if self.extra_paths.is_empty() {
            return;
        }
        let current_path = std::env::var("PATH").unwrap_or_default();
        let separator = if cfg!(windows) { ";" } else { ":" };
        let new_path = format!(
            "{}{}{}",
            self.extra_paths.join(separator),
            separator,
            current_path,
        );
        std::env::set_var("PATH", &new_path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = ShellConfig::default();
        assert_eq!(config.history_size, 10_000);
        assert!(config.syntax_highlighting);
        assert!(config.tab_completion);
    }

    #[test]
    fn test_parse_config() {
        let toml_str = r#"
prompt_format = "$ "
history_size = 5000
syntax_highlighting = false
tab_completion = true
editor = "nano"
"#;
        let config: ShellConfig = toml::from_str(toml_str).unwrap();
        assert_eq!(config.prompt_format, "$ ");
        assert_eq!(config.history_size, 5000);
        assert!(!config.syntax_highlighting);
        assert_eq!(config.editor, "nano");
    }
}
