//! Run untrusted commands and AI agents in a lightweight sandbox. No containers, no VMs, just one binary.
//!
//! Curl up before you run

mod tui;
use ratatui::{DefaultTerminal, restore, try_init};
use std::io::Result;
use tui::App;

/// Sets up the terminal, runs the application and always restores the terminal on exit.
fn main() -> Result<()> {
    let mut terminal: DefaultTerminal = try_init()?;
    let result: Result<()> = App::new().run(&mut terminal);
    restore();
    result
}
