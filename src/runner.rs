//! Runs a sandboxed command and connects it with the user.

use std::{
    io::{
        BufRead, BufReader, Error, ErrorKind, IsTerminal, PipeReader, Read, Result, Write, copy,
        stderr, stdin, stdout,
    },
    thread::{JoinHandle, spawn},
    time::Duration,
};

use crate::{
    project::{FILE, Project},
    sandbox::{Account, Command, Password, Policy, Process, Sandbox, Size},
    terminal::{Filter, Terminal, ask, confirm, native},
};

/// Time between checks for changes in the size of the terminal.
const INTERVAL: Duration = Duration::from_millis(100);
/// Number of bytes read at once from an interactive command.
const CHUNK: usize = 8192;

/// Connects a sandbox with the standard input and output.
pub struct Runner {
    /// Sandbox where the commands run.
    sandbox: Box<dyn Sandbox>,
}

impl Runner {
    /// Creates a runner on top of the given sandbox.
    pub fn new(sandbox: Box<dyn Sandbox>) -> Self {
        Self { sandbox }
    }

    /// Asks the user to approve the permissions of a project, unless they already did.
    ///
    /// Without a terminal it fails, because nobody could answer.
    pub fn review(&self, project: &Project) -> Result<()> {
        if project.is_approved()? {
            return Ok(());
        }
        if !stdin().is_terminal() || !stderr().is_terminal() {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                format!(
                    "{FILE} is new or has changed; approve it from a terminal or use --no-config"
                ),
            ));
        }
        eprintln!("{FILE} is new or has changed. It asks for these permissions:");
        for line in project.describe() {
            eprintln!("  {line}");
        }
        if !confirm("Allow them from now on?")? {
            return Err(Error::new(
                ErrorKind::PermissionDenied,
                format!("{FILE} was not approved"),
            ));
        }
        project.approve()
    }

    /// Asks for the password of a profile, twice if it is new.
    pub fn log_in(&self, name: String) -> Result<Account> {
        let password: Password = if self.sandbox.has_profile(&name)? {
            ask(&format!("Password for '{name}'"))?
        } else {
            Self::choose(&name)?
        };
        Ok(Account { name, password })
    }

    /// Asks for the current password of a profile and a new one, and changes it.
    pub fn change_password(&self, name: String) -> Result<()> {
        if !self.sandbox.has_profile(&name)? {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("the profile '{name}' does not exist"),
            ));
        }
        let account: Account = self.log_in(name)?;
        let password: Password = Self::choose(&account.name)?;
        self.sandbox.change_password(&account, &password)
    }

    /// Asks for a new password twice, because a mistake would make the profile unusable.
    fn choose(name: &str) -> Result<Password> {
        let password: Password = ask(&format!("New password for '{name}'"))?;
        if ask("Repeat it")? != password {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "the passwords do not match",
            ));
        }
        Ok(password)
    }

    /// Runs a command until it ends and returns its exit code.
    ///
    /// The command is interactive only when the user is at a terminal. The thread that reads
    /// the keyboard is never joined, because it stays blocked until the next key.
    pub fn run(&self, command: &Command, policy: &Policy) -> Result<u32> {
        let terminal: Option<Box<dyn Terminal>> = native()?;
        let mut size: Option<Size> = terminal
            .as_deref()
            .map(|terminal: &dyn Terminal| terminal.size())
            .transpose()?;
        let mut process: Box<dyn Process> = self.sandbox.spawn(command, policy, size)?;
        let printer: Option<JoinHandle<Result<()>>> =
            process
                .take_output()
                .map(|output: PipeReader| match terminal {
                    Some(_) => spawn(move || Self::show(output)),
                    None => spawn(move || Self::print(output)),
                });
        if let (Some(terminal), Some(mut input)) = (&terminal, process.take_input()) {
            let mut keyboard: Box<dyn Read + Send> = terminal.keyboard();
            let _: JoinHandle<Result<u64>> = spawn(move || copy(&mut keyboard, &mut input));
        }

        let code: u32 = loop {
            let code: Option<u32> = process.poll(INTERVAL)?;
            let Some(code): Option<u32> = code else {
                Self::follow(terminal.as_deref(), &mut size, process.as_mut())?;
                continue;
            };
            break code;
        };
        let Some(printer): Option<JoinHandle<Result<()>>> = printer else {
            return Ok(code);
        };
        printer.join().expect("the printer thread panicked")?;
        Ok(code)
    }

    /// Resizes the terminal of the command when the user's terminal changes.
    fn follow(
        terminal: Option<&dyn Terminal>,
        size: &mut Option<Size>,
        process: &mut dyn Process,
    ) -> Result<()> {
        let Some(terminal): Option<&dyn Terminal> = terminal else {
            return Ok(());
        };
        let current: Size = terminal.size()?;
        if *size != Some(current) {
            process.resize(current)?;
            *size = Some(current);
        }
        Ok(())
    }

    /// Shows the screen of an interactive command as soon as it changes.
    fn show(mut output: PipeReader) -> Result<()> {
        let mut filter: Filter = Filter::new();
        let mut buffer: Vec<u8> = vec![0; CHUNK];
        loop {
            let count: usize = output.read(&mut buffer)?;
            if count == 0 {
                return Ok(());
            }
            stdout().write_all(&filter.apply(&buffer[..count]))?;
            stdout().flush()?;
        }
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
