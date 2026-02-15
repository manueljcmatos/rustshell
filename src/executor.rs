use std::fs::{File, OpenOptions};
use std::io::Write;
use std::process::{Command as StdCommand, Stdio};

use crate::builtins::Builtins;
use crate::parser::Command;

/// The command executor. Routes commands to either built-in handlers
/// or spawns external processes, handling pipes and redirections.
pub struct Executor {
    builtins: Builtins,
}

impl Executor {
    pub fn new() -> Self {
        Executor {
            builtins: Builtins::new(),
        }
    }

    /// Execute a parsed command. Built-in commands are handled in-process;
    /// everything else is dispatched to the OS.
    pub fn execute(&mut self, cmd: &Command) -> Result<(), String> {
        if cmd.name.is_empty() {
            return Ok(());
        }

        // Check for built-in commands first
        if self.builtins.is_builtin(&cmd.name) {
            let output = self.builtins.execute(&cmd.name, &cmd.args)?;

            // If the builtin produced output and there's a pipe, feed it forward
            if let Some(ref pipe_cmd) = cmd.pipe_to {
                return self.execute_external_with_stdin(pipe_cmd, output.as_bytes());
            }

            // Handle output redirection for builtins
            if let Some(ref redirect) = cmd.stdout_redirect {
                let mut file = if redirect.append {
                    OpenOptions::new()
                        .create(true)
                        .append(true)
                        .open(&redirect.file)
                } else {
                    File::create(&redirect.file)
                }
                .map_err(|e| format!("cannot open '{}': {}", redirect.file, e))?;

                file.write_all(output.as_bytes())
                    .map_err(|e| format!("write error: {}", e))?;
            } else if !output.is_empty() {
                print!("{}", output);
            }

            return Ok(());
        }

        // Check if command is an alias
        if let Some(alias_value) = self.builtins.resolve_alias(&cmd.name) {
            // Re-parse the alias expansion with original args appended
            let mut expanded = alias_value.clone();
            for arg in &cmd.args {
                expanded.push(' ');
                expanded.push_str(arg);
            }
            let expanded_cmds = crate::parser::Parser::parse(&expanded);
            for ecmd in &expanded_cmds {
                self.execute(ecmd)?;
            }
            return Ok(());
        }

        // External command
        self.execute_external(cmd)
    }

    /// Execute an external command, handling pipes and redirections.
    fn execute_external(&self, cmd: &Command) -> Result<(), String> {
        let mut process = StdCommand::new(&cmd.name);
        process.args(&cmd.args);

        // Handle stdin redirect from file
        if let Some(ref file) = cmd.stdin_redirect {
            let f = File::open(file)
                .map_err(|e| format!("cannot open '{}': {}", file, e))?;
            process.stdin(Stdio::from(f));
        }

        // If piping, capture stdout
        if cmd.pipe_to.is_some() {
            process.stdout(Stdio::piped());
        } else if let Some(ref redirect) = cmd.stdout_redirect {
            // Direct stdout to file
            let f = if redirect.append {
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&redirect.file)
            } else {
                File::create(&redirect.file)
            }
            .map_err(|e| format!("cannot open '{}': {}", redirect.file, e))?;
            process.stdout(Stdio::from(f));
        }

        // Background execution
        if cmd.background {
            let child = process
                .spawn()
                .map_err(|e| format!("{}: command not found ({})", cmd.name, e))?;
            println!("[bg] pid {}", child.id());
            return Ok(());
        }

        let mut child = process
            .spawn()
            .map_err(|e| format!("{}: command not found ({})", cmd.name, e))?;

        // If there's a pipe target, read the output and feed it to the next command
        if let Some(ref pipe_cmd) = cmd.pipe_to {
            let output = child
                .wait_with_output()
                .map_err(|e| format!("pipe error: {}", e))?;

            if !output.status.success() && output.stdout.is_empty() {
                // Allow partial failures in pipelines
            }

            return self.execute_external_with_stdin(pipe_cmd, &output.stdout);
        }

        // Wait for the child to finish
        let status = child.wait().map_err(|e| format!("wait error: {}", e))?;

        if !status.success() {
            // Don't print an error for non-zero exit codes; the command itself
            // usually prints its own error messages.
        }

        Ok(())
    }

    /// Execute a command with provided bytes piped into its stdin.
    /// Used for multi-stage pipelines.
    fn execute_external_with_stdin(&self, cmd: &Command, input: &[u8]) -> Result<(), String> {
        // If this stage is also a builtin, we don't support piping into builtins yet
        // so we fall through to external execution.

        let mut process = StdCommand::new(&cmd.name);
        process.args(&cmd.args);
        process.stdin(Stdio::piped());

        // Recursively handle further pipes
        if cmd.pipe_to.is_some() {
            process.stdout(Stdio::piped());
        } else if let Some(ref redirect) = cmd.stdout_redirect {
            let f = if redirect.append {
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&redirect.file)
            } else {
                File::create(&redirect.file)
            }
            .map_err(|e| format!("cannot open '{}': {}", redirect.file, e))?;
            process.stdout(Stdio::from(f));
        }

        let mut child = process
            .spawn()
            .map_err(|e| format!("{}: command not found ({})", cmd.name, e))?;

        // Write input data to the child's stdin
        if let Some(ref mut stdin) = child.stdin {
            let _ = stdin.write_all(input);
        }
        // Drop stdin to signal EOF
        drop(child.stdin.take());

        // If there's another pipe stage, continue the chain
        if let Some(ref pipe_cmd) = cmd.pipe_to {
            let output = child
                .wait_with_output()
                .map_err(|e| format!("pipe error: {}", e))?;
            return self.execute_external_with_stdin(pipe_cmd, &output.stdout);
        }

        child.wait().map_err(|e| format!("wait error: {}", e))?;
        Ok(())
    }
}
