use colored::*;
use chrono::Local;

use crate::config::ShellConfig;

/// Builds the interactive prompt string displayed before each command input.
/// Supports showing username, hostname, current directory (with ~ substitution),
/// timestamp, and a colored indicator symbol.
pub struct PromptBuilder {
    format: String,
}

impl PromptBuilder {
    pub fn new(config: &ShellConfig) -> Self {
        PromptBuilder {
            format: config.prompt_format.clone(),
        }
    }

    /// Build the prompt string with current values.
    /// Returns a string containing ANSI color codes.
    pub fn build(&self) -> String {
        let user = whoami::username();
        let host = whoami::fallible::hostname().unwrap_or_else(|_| "unknown".to_string());

        let cwd = std::env::current_dir()
            .map(|p| {
                let home = dirs::home_dir().unwrap_or_default();
                if let Ok(suffix) = p.strip_prefix(&home) {
                    let suffix_str = suffix.display().to_string();
                    if suffix_str.is_empty() {
                        "~".to_string()
                    } else {
                        format!("~/{}", suffix_str.replace('\\', "/"))
                    }
                } else {
                    p.display().to_string()
                }
            })
            .unwrap_or_else(|_| "?".to_string());

        let time = Local::now().format("%H:%M:%S").to_string();

        let git_branch = self.get_git_branch();

        // Build the prompt line
        let mut prompt = String::new();

        // Top line: user@host path (git branch) [time]
        prompt.push_str(&format!(
            "{}{}{} {} ",
            user.cyan().bold(),
            "@".dimmed(),
            host.blue(),
            cwd.green().bold(),
        ));

        if let Some(ref branch) = git_branch {
            prompt.push_str(&format!(
                "{}{}{} ",
                "(".dimmed(),
                branch.magenta(),
                ")".dimmed(),
            ));
        }

        prompt.push_str(&format!("{}", "[".dimmed()));
        prompt.push_str(&format!("{}", time.yellow()));
        prompt.push_str(&format!("{}\n", "]".dimmed()));

        // Second line: the actual input indicator
        prompt.push_str(&format!("{} ", ">>".magenta().bold()));

        prompt
    }

    /// Attempt to read the current git branch name by looking for .git/HEAD.
    fn get_git_branch(&self) -> Option<String> {
        let cwd = std::env::current_dir().ok()?;
        let mut dir = cwd.as_path();

        loop {
            let head_path = dir.join(".git").join("HEAD");
            if head_path.exists() {
                let content = std::fs::read_to_string(&head_path).ok()?;
                let content = content.trim();
                if let Some(branch) = content.strip_prefix("ref: refs/heads/") {
                    return Some(branch.to_string());
                }
                // Detached HEAD -- show short hash
                return Some(content.chars().take(8).collect());
            }
            dir = dir.parent()?;
        }
    }
}
