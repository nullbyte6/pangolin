//! Run untrusted commands and AI agents in a lightweight sandbox. No containers, no VMs, just one binary.
//!
//! Curl up before you run

mod cli;
mod project;
mod runner;
mod terminal;
mod tui;
use cli::Cli;
use pangolin::{sandbox, storage};
use project::Project;
use ratatui::{DefaultTerminal, restore, try_init};
use runner::Runner;
use sandbox::{Sandbox, native};
use std::{env::args_os, io::Result, process::exit, rc::Rc};
use tui::App;

/// Exit code for errors of pangolin itself, as opposed to those of the command.
const FAILURE: i32 = 125;

/// Runs what the user asked for and exits with the resulting code.
fn main() {
    match start() {
        Ok(code) => exit(code),
        Err(error) => {
            eprintln!("pangolin: {error}");
            exit(FAILURE);
        }
    }
}

/// Does what the user asked for and returns the exit code.
fn start() -> Result<i32> {
    match Cli::parse(args_os().skip(1))? {
        Cli::Tui => open_tui(native()?.into()).map(|()| 0),
        Cli::Password { name } => {
            Runner::new(native()?).change_password(name)?;
            println!("Password changed");
            Ok(0)
        }
        Cli::Run {
            command,
            mut policy,
            config,
            mut profile,
        } => {
            let runner: Runner = Runner::new(native()?);
            if config && let Some(project) = Project::find()? {
                runner.review(&project)?;
                policy.network |= project.network;
                policy.workspace = policy.workspace.or(project.workspace);
                policy.read.extend(project.read);
                policy.variables = project.env.expand()?;
                profile = profile.or(project.profile);
            }
            policy.profile = profile
                .map(|name: String| runner.log_in(name))
                .transpose()?;
            let code: u32 = runner.run(&command, &policy)?;
            Ok(code as i32)
        }
    }
}

/// Sets up the terminal, runs the application and always restores the terminal on exit.
fn open_tui(sandbox: Rc<dyn Sandbox>) -> Result<()> {
    let mut terminal: DefaultTerminal = try_init()?;
    let result: Result<()> = App::new(sandbox).run(&mut terminal);
    restore();
    result
}
