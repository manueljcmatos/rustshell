use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

/// Manages persistent command history. History is stored line-by-line in
/// `~/.rustshell_history` and loaded/saved across sessions.
pub struct HistoryManager {
    path: PathBuf,
    entries: Vec<String>,
    max_size: usize,
}

impl HistoryManager {
    /// Create a new HistoryManager and load existing history from disk.
    pub fn new() -> Self {
        let path = dirs::home_dir()
            .map(|h| h.join(".rustshell_history"))
            .unwrap_or_else(|| PathBuf::from(".rustshell_history"));

        let mut manager = HistoryManager {
            path,
            entries: Vec::new(),
            max_size: 10_000,
        };

        manager.load();
        manager
    }

    /// Create a HistoryManager with a custom maximum size.
    pub fn with_max_size(max_size: usize) -> Self {
        let mut manager = Self::new();
        manager.max_size = max_size;
        manager
    }

    /// Return the path to the history file.
    pub fn get_path(&self) -> PathBuf {
        self.path.clone()
    }

    /// Add a command to in-memory history and append it to the file.
    pub fn add(&mut self, command: &str) {
        let command = command.trim().to_string();
        if command.is_empty() {
            return;
        }

        // Don't add duplicates of the immediately previous command
        if self.entries.last().map_or(false, |last| last == &command) {
            return;
        }

        self.entries.push(command.clone());

        // Trim to max size
        if self.entries.len() > self.max_size {
            let excess = self.entries.len() - self.max_size;
            self.entries.drain(..excess);
        }

        // Append to file immediately for crash safety
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = writeln!(file, "{}", command);
        }
    }

    /// Load history entries from the file on disk.
    fn load(&mut self) {
        if !self.path.exists() {
            return;
        }

        if let Ok(content) = fs::read_to_string(&self.path) {
            self.entries = content
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(|l| l.to_string())
                .collect();

            // Trim to max size (keep most recent)
            if self.entries.len() > self.max_size {
                let excess = self.entries.len() - self.max_size;
                self.entries.drain(..excess);
            }
        }
    }

    /// Write the full history buffer to disk, replacing the file.
    /// Called on graceful exit to compact the history file.
    pub fn save(&self) {
        if let Ok(mut file) = fs::File::create(&self.path) {
            for entry in &self.entries {
                let _ = writeln!(file, "{}", entry);
            }
        }
    }

    /// Search history for entries containing the given pattern.
    pub fn search(&self, pattern: &str) -> Vec<&str> {
        self.entries
            .iter()
            .filter(|e| e.contains(pattern))
            .map(|e| e.as_str())
            .collect()
    }

    /// Return all history entries.
    pub fn entries(&self) -> &[String] {
        &self.entries
    }

    /// Return the number of history entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if history is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}
