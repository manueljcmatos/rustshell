mod shell;
mod builtins;
mod executor;
mod parser;
mod prompt;
mod history;
mod config;
mod highlighter;
mod completer;

use shell::Shell;

fn main() {
    let mut shell = Shell::new();
    shell.run();
}
