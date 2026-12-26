//! Ways of connecting a command with the outside.

mod pipes;
mod pseudo_console;

pub use pipes::Pipes;
pub use pseudo_console::PseudoConsole;

use std::io::{PipeReader, PipeWriter, Result};

use windows::Win32::System::Threading::{PROCESS_CREATION_FLAGS, STARTUPINFOW};

use super::attributes::Attributes;
use crate::sandbox::Size;

/// Input and output of a command. It never exposes the user's own console, because a
/// command attached to it could type into the user's shell.
pub trait Stdio {
    /// Adds the attribute that connects the new process.
    fn attach<'a>(&'a self, attributes: &mut Attributes<'a>) -> Result<()>;

    /// Fills in the standard handles and returns the creation flags that go with them.
    fn configure(&self, startup: &mut STARTUPINFOW) -> PROCESS_CREATION_FLAGS;

    /// Hands over the writing end of the input, if the command accepts any.
    fn take_input(&mut self) -> Option<PipeWriter>;

    /// Hands over the reading end of the output.
    fn take_output(&mut self) -> Option<PipeReader>;

    /// Tells the command that the terminal changed its size.
    fn resize(&self, size: Size) -> Result<()>;

    /// Releases the side of the command, so that the output ends once everything is read.
    fn close(&mut self);
}
