//! Description of the command to run.

use std::ffi::OsString;

/// An untrusted program and its arguments.
pub struct Command {
    /// Program name, searched in the path, or its full location.
    pub program: OsString,
    /// Arguments passed to the program.
    pub args: Vec<OsString>,
}
