//! The user's terminal while an interactive command controls it.

#[cfg(windows)]
mod console;
mod filter;
mod prompt;

pub use filter::Filter;
pub use prompt::{ask, confirm};

use std::io::{Read, Result};

#[cfg(windows)]
use console::ConsoleTerminal;

use crate::sandbox::Size;

/// A terminal in raw mode: every key goes to the command. Dropping it restores the terminal.
pub trait Terminal {
    /// Returns the current size.
    fn size(&self) -> Result<Size>;

    /// Returns a reader with everything the user types.
    fn keyboard(&self) -> Box<dyn Read + Send>;
}

/// Takes control of the terminal, or returns `None` if input or output are redirected.
#[cfg(windows)]
pub fn native() -> Result<Option<Box<dyn Terminal>>> {
    let terminal: Option<ConsoleTerminal> = ConsoleTerminal::open()?;
    Ok(terminal.map(|terminal: ConsoleTerminal| Box::new(terminal) as Box<dyn Terminal>))
}

/// Returns `None`, because interactive commands are only supported on Windows.
#[cfg(not(windows))]
pub fn native() -> Result<Option<Box<dyn Terminal>>> {
    Ok(None)
}
