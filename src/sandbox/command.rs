//! Description of the command to run.

use std::{ffi::OsString, mem::take, vec::IntoIter};

/// An untrusted program and its arguments.
pub struct Command {
    /// Program name, searched in the path, or its full location.
    pub program: OsString,
    /// Arguments passed to the program.
    pub args: Vec<OsString>,
}

impl Command {
    /// Splits a line at its spaces, except inside double quotes. Returns `None` if it is empty.
    pub fn parse(line: &str) -> Option<Self> {
        let mut parts: Vec<OsString> = Vec::new();
        let mut part: String = String::new();
        let mut quoted: bool = false;
        let mut started: bool = false;
        for character in line.chars() {
            match character {
                '"' => {
                    quoted = !quoted;
                    started = true;
                }
                _ if character.is_whitespace() && !quoted => {
                    if started {
                        parts.push(take(&mut part).into());
                    }
                    started = false;
                }
                _ => {
                    part.push(character);
                    started = true;
                }
            }
        }
        if started {
            parts.push(part.into());
        }
        let mut parts: IntoIter<OsString> = parts.into_iter();
        Some(Self {
            program: parts.next()?,
            args: parts.collect(),
        })
    }
}
