//! Command line arguments.

use std::{
    ffi::OsString,
    io::{Error, ErrorKind, Result},
};

use crate::sandbox::{Command, Policy};

/// Shown when the arguments are not valid.
const USAGE: &str = "usage: pangolin [run [--net] [--] <program> [args...]]";

/// What the user asked for.
pub enum Cli {
    /// Open the terminal interface.
    Tui,
    /// Run a command inside the sandbox.
    Run {
        /// Command to run.
        command: Command,
        /// Permissions of the command.
        policy: Policy,
    },
}

impl Cli {
    /// Parses the arguments, without the name of the binary.
    pub fn parse(args: impl Iterator<Item = OsString>) -> Result<Self> {
        let mut args: Vec<OsString> = args.collect();
        if args.is_empty() {
            return Ok(Self::Tui);
        }
        if args.remove(0) != "run" {
            return Err(Self::usage());
        }

        let mut policy: Policy = Policy::default();
        if args.first().is_some_and(|arg: &OsString| arg == "--net") {
            policy.network = true;
            args.remove(0);
        }
        if args.first().is_some_and(|arg: &OsString| arg == "--") {
            args.remove(0);
        } else if args
            .first()
            .is_some_and(|arg: &OsString| arg.to_string_lossy().starts_with('-'))
        {
            return Err(Self::usage());
        }
        if args.is_empty() {
            return Err(Self::usage());
        }
        let program: OsString = args.remove(0);
        Ok(Self::Run {
            command: Command { program, args },
            policy,
        })
    }

    /// Builds the error for invalid arguments.
    fn usage() -> Error {
        Error::new(ErrorKind::InvalidInput, USAGE)
    }
}
