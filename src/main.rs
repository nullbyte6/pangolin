//! Run untrusted commands and AI agents in a lightweight sandbox. No containers, no VMs, just one binary.
//!
//! Curl up before you run

mod tui;
use std::io;
use tui::App;

/// Sets up the terminal, runs the application and always restores the terminal on exit.
fn main() -> io::Result<()> {
    let mut terminal = ratatui::try_init()?;
    let result = App::new().run(&mut terminal);
    ratatui::restore();
    result
}
