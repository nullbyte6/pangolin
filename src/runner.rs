//! Runs a sandboxed command and shows its output.

use std::{
    io::{BufRead, BufReader, IsTerminal, PipeReader, Result, Write, copy, stdout},
    thread::{JoinHandle, spawn},
};

use crate::sandbox::{Command, Policy, Process, Sandbox};

/// Connects a sandbox with the standard output.
pub struct Runner {
    /// Sandbox where the commands run.
    sandbox: Box<dyn Sandbox>,
}

impl Runner {
    /// Creates a runner on top of the given sandbox.
    pub fn new(sandbox: Box<dyn Sandbox>) -> Self {
        Self { sandbox }
    }

    /// Runs a command until it ends and returns its exit code.
    pub fn run(&self, command: &Command, policy: &Policy) -> Result<u32> {
        let mut process: Box<dyn Process> = self.sandbox.spawn(command, policy)?;
        let printer: Option<JoinHandle<Result<()>>> = process
            .take_output()
            .map(|output: PipeReader| spawn(move || Self::print(output)));
        let code: u32 = process.wait()?;
        let Some(printer): Option<JoinHandle<Result<()>>> = printer else {
            return Ok(code);
        };
        printer.join().expect("the printer thread panicked")?;
        Ok(code)
    }

    /// Copies the output unchanged to files and pipes, and cleaned up to terminals.
    fn print(mut output: PipeReader) -> Result<()> {
        if !stdout().is_terminal() {
            copy(&mut output, &mut stdout())?;
            return stdout().flush();
        }
        let mut reader: BufReader<PipeReader> = BufReader::new(output);
        let mut line: Vec<u8> = Vec::new();
        while reader.read_until(b'\n', &mut line)? > 0 {
            let text: String = String::from_utf8_lossy(&line)
                .chars()
                .map(Self::printable)
                .collect();
            stdout().write_all(text.as_bytes())?;
            line.clear();
        }
        stdout().flush()
    }

    /// Replaces control characters, which could manipulate the user's terminal.
    fn printable(character: char) -> char {
        match character {
            '\n' | '\r' | '\t' => character,
            _ if character.is_control() => '\u{FFFD}',
            _ => character,
        }
    }
}
