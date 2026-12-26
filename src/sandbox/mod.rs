//! Isolated execution of untrusted commands, independent of the operating system.

#[cfg(windows)]
mod appcontainer;
mod command;
mod policy;

pub use command::Command;
pub use policy::Policy;

#[cfg(windows)]
use appcontainer::AppContainerSandbox;
#[cfg(not(windows))]
use std::io::{Error, ErrorKind};
use std::io::{PipeReader, Result};

/// A mechanism able to run commands in isolation.
pub trait Sandbox {
    /// Starts a command under the given policy, or fails without running it.
    fn spawn(&self, command: &Command, policy: &Policy) -> Result<Box<dyn Process>>;
}

/// A command running inside a sandbox. Dropping it kills the command.
pub trait Process {
    /// Hands over the combined standard output and error. Only the first call returns it.
    fn take_output(&mut self) -> Option<PipeReader>;

    /// Waits for the command, kills any process it left behind and returns its exit code.
    fn wait(&mut self) -> Result<u32>;
}

/// Returns the sandbox of the current operating system.
#[cfg(windows)]
pub fn native() -> Result<Box<dyn Sandbox>> {
    Ok(Box::new(AppContainerSandbox))
}

/// Fails, because commands must never run without isolation.
#[cfg(not(windows))]
pub fn native() -> Result<Box<dyn Sandbox>> {
    Err(Error::new(
        ErrorKind::Unsupported,
        "no sandbox is available for this operating system",
    ))
}
