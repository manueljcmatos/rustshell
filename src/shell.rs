use std::process;
use rustyline::error::ReadlineError;
use rustyline::{Editor, Config as RlConfig};

use crate::executor::Executor;
use crate::parser::Parser;
use crate::prompt::PromptBuilder;
use crate::config::ShellConfig;
use crate::history::HistoryManager;
use crate::completer::ShellCompleter;

/// The main shell structure that ties together all subsystems:
/// configuration, command execution, prompt rendering, and history.
pub struct Shell {
    config: ShellConfig,
    executor: Executor,
    prompt: PromptBuilder,
    history: HistoryManager,
}

impl Shell {
    /// Create a new Shell instance, loading configuration and history.
    pub fn new() -> Self {
        let config = ShellConfig::load();
        let history = HistoryManager::new();

        // Attempt to load startup script (~/.rustshellrc)
        if let Some(rc_path) = dirs::home_dir().map(|h| h.join(".rustshellrc")) {
            if rc_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&rc_path) {
                    // We'll execute startup commands after full construction
                    // by storing them and processing in run()
                    let _ = content; // processed in run() via executor
                }
            }
        }

        Shell {
            executor: Executor::new(),
            prompt: PromptBuilder::new(&config),
            config,
            history,
        }
    }

    /// Execute startup commands from ~/.rustshellrc
    fn run_startup_script(&mut self) {
        if let Some(rc_path) = dirs::home_dir().map(|h| h.join(".rustshellrc")) {
            if rc_path.exists() {
                if let Ok(content) = std::fs::read_to_string(&rc_path) {
                    for line in content.lines() {
                        let line = line.trim();
                        if line.is_empty() || line.starts_with('#') {
                            continue;
                        }
                        let commands = Parser::parse(line);
                        for cmd in &commands {
                            let _ = self.executor.execute(cmd);
                        }
                    }
                }
            }
        }
    }

    /// Run the main read-eval-print loop.
    pub fn run(&mut self) {
        // Execute startup script first
        self.run_startup_script();

        let rl_config = RlConfig::builder()
            .history_ignore_space(true)
            .completion_type(rustyline::CompletionType::List)
            .edit_mode(rustyline::EditMode::Emacs)
            .build();

        let helper = ShellCompleter::new();
        let mut rl: Editor<ShellCompleter, rustyline::history::DefaultHistory> =
            Editor::with_config(rl_config).expect("Failed to initialize line editor");
        rl.set_helper(Some(helper));

        // Load persistent history
        let history_path = self.history.get_path();
        let _ = rl.load_history(&history_path);

        // Welcome banner
        println!("\x1b[36m");
        println!(r"    ____             __  _____ __         ____");
        println!(r"   / __ \__  _______/ /_/ ___// /_  ___  / / /");
        println!(r"  / /_/ / / / / ___/ __/\__ \/ __ \/ _ \/ / / ");
        println!(r" / _, _/ /_/ (__  ) /_ ___/ / / / /  __/ / /  ");
        println!(r"/_/ |_|\__,_/____/\__//____/_/ /_/\___/_/_/   ");
        println!("\x1b[0m");
        println!("\x1b[36mRustShell v1.0.0\x1b[0m  --  Type \x1b[33mhelp\x1b[0m for commands, \x1b[33mexit\x1b[0m to quit.\n");

        loop {
            let prompt_str = self.prompt.build();
            match rl.readline(&prompt_str) {
                Ok(line) => {
                    let line = line.trim().to_string();
                    if line.is_empty() {
                        continue;
                    }

                    // Add to history
                    let _ = rl.add_history_entry(&line);
                    self.history.add(&line);

                    // Parse the input into one or more commands
                    let commands = Parser::parse(&line);

                    for cmd in &commands {
                        match cmd.name.as_str() {
                            "exit" | "quit" => {
                                let _ = rl.save_history(&history_path);
                                self.history.save();
                                println!("Goodbye!");
                                process::exit(0);
                            }
                            "" => continue,
                            _ => {
                                if let Err(e) = self.executor.execute(cmd) {
                                    eprintln!("\x1b[31mrustshell: {}\x1b[0m", e);
                                }
                            }
                        }
                    }
                }
                Err(ReadlineError::Interrupted) => {
                    // Ctrl+C: cancel current line, print new prompt
                    println!("^C");
                    continue;
                }
                Err(ReadlineError::Eof) => {
                    // Ctrl+D: save and exit
                    let _ = rl.save_history(&history_path);
                    self.history.save();
                    println!("exit");
                    break;
                }
                Err(err) => {
                    eprintln!("\x1b[31mReadline error: {:?}\x1b[0m", err);
                    break;
                }
            }
        }
    }
}
