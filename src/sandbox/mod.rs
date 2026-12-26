//! Isolated execution of untrusted commands, independent of the operating system.

mod account;
#[cfg(windows)]
mod appcontainer;
mod command;
mod policy;
mod size;

pub use account::{Account, Password};
pub use command::Command;
pub use policy::Policy;
pub use size::Size;

#[cfg(windows)]
use appcontainer::AppContainerSandbox;
#[cfg(not(windows))]
use std::io::{Error, ErrorKind};
use std::{
    io::{PipeReader, PipeWriter, Result},
    time::Duration,
};

/// A mechanism able to run commands in isolation.
pub trait Sandbox {
    /// Returns whether a persistent profile exists, or fails if its name is not valid.
    fn has_profile(&self, name: &str) -> Result<bool>;

    /// Changes the password of a persistent profile and keeps its content.
    fn change_password(&self, account: &Account, password: &Password) -> Result<()>;

    /// Starts a command under the given policy, or fails without running it.
    ///
    /// With a terminal size the command gets a private terminal and can be interactive.
    /// Without it the command has no input and its output is plain.
    fn spawn(
        &self,
        command: &Command,
        policy: &Policy,
        terminal: Option<Size>,
    ) -> Result<Box<dyn Process>>;
}

/// A command running inside a sandbox. Dropping it kills the command.
pub trait Process {
    /// Hands over the input of an interactive command. Only the first call returns it.
    fn take_input(&mut self) -> Option<PipeWriter>;

    /// Hands over the combined standard output and error. Only the first call returns it.
    /// Whoever takes it must keep reading until the end, or the command will block.
    fn take_output(&mut self) -> Option<PipeReader>;

    /// Changes the size of the terminal of an interactive command.
    fn resize(&mut self, size: Size) -> Result<()>;

    /// Kills the command. The next call to `poll` returns its exit code.
    fn kill(&mut self) -> Result<()>;

    /// Waits up to the given time. Once the command ends, kills any process it left behind
    /// and returns its exit code.
    fn poll(&mut self, timeout: Duration) -> Result<Option<u32>>;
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
