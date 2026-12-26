//! Command line arguments.

use std::{
    ffi::OsString,
    io::{Error, ErrorKind, Result},
    iter::Peekable,
    path::PathBuf,
};

use crate::sandbox::{Command, Policy};

/// Shown when the arguments are not valid.
const USAGE: &str = "usage: pangolin [run [--net] [--workspace <folder>] [--read <folder>]... [--profile <name>] [--] <program> [args...]]";

/// What the user asked for.
pub enum Cli {
    /// Open the terminal interface.
    Tui,
    /// Run a command inside the sandbox.
    Run {
        /// Command to run.
        command: Command,
        /// Permissions of the command.
        policy: Box<Policy>,
        /// Name of the persistent profile, whose password has to be asked.
        profile: Option<String>,
    },
}

impl Cli {
    /// Parses the arguments, without the name of the binary.
    pub fn parse<I: Iterator<Item = OsString>>(args: I) -> Result<Self> {
        let mut args: Peekable<I> = args.peekable();
        if args.peek().is_none() {
            return Ok(Self::Tui);
        }
        if args.next().is_none_or(|arg: OsString| arg != "run") {
            return Err(Self::usage());
        }

        let mut policy: Policy = Policy::default();
        let mut profile: Option<String> = None;
        while let Some(option) =
            args.next_if(|arg: &OsString| arg.to_string_lossy().starts_with('-'))
        {
            match option.to_str() {
                Some("--net") => policy.network = true,
                Some("--workspace") => {
                    let path: OsString = args.next().ok_or_else(Self::usage)?;
                    policy.workspace = Some(PathBuf::from(path));
                }
                Some("--read") => {
                    let path: OsString = args.next().ok_or_else(Self::usage)?;
                    policy.read.push(PathBuf::from(path));
                }
                Some("--profile") => {
                    let name: OsString = args.next().ok_or_else(Self::usage)?;
                    profile = Some(name.to_string_lossy().into_owned());
                }
                Some("--") => break,
                _ => return Err(Self::usage()),
            }
        }
        let program: OsString = args.next().ok_or_else(Self::usage)?;
        Ok(Self::Run {
            command: Command {
                program,
                args: args.collect(),
            },
            policy: Box::new(policy),
            profile,
        })
    }

    /// Builds the error for invalid arguments.
    fn usage() -> Error {
        Error::new(ErrorKind::InvalidInput, USAGE)
    }
}
