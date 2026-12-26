//! Conversion of commands and environments to the formats Windows expects.

use std::{
    collections::BTreeMap,
    env::var_os,
    ffi::{OsStr, OsString},
    io::{Error, ErrorKind, Result},
    iter::{once, repeat_n},
    os::windows::ffi::OsStrExt,
    path::Path,
};

use crate::sandbox::{Command, Policy};

/// Double quote as a UTF-16 unit.
const QUOTE: u16 = b'"' as u16;
/// Backslash as a UTF-16 unit.
const BACKSLASH: u16 = b'\\' as u16;
/// Space as a UTF-16 unit.
const SPACE: u16 = b' ' as u16;
/// Variables that point to the home of the command instead of the user's real folders.
/// Windows points to the temporary private folder on its own with `LOCALAPPDATA`, `TEMP` and `TMP`.
const HOME: [&str; 3] = ["APPDATA", "HOME", "USERPROFILE"];

/// Joins the program and its arguments into a null-terminated command line.
pub fn command_line(command: &Command) -> Result<Vec<u16>> {
    let mut line: Vec<u16> = Vec::new();
    for part in once(&command.program).chain(&command.args) {
        if part.encode_wide().any(|unit: u16| unit == 0) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "null character in the command",
            ));
        }
        if !line.is_empty() {
            line.push(SPACE);
        }
        quote(part, &mut line);
    }
    line.push(0);
    Ok(line)
}

/// Appends an argument, quoted only when needed so that the program reads it back unchanged.
///
/// Backslashes are special only before a quote, where they must be doubled.
fn quote(part: &OsStr, line: &mut Vec<u16>) {
    let special: [u16; 3] = [SPACE, b'\t' as u16, QUOTE];
    if !part.is_empty() && !part.encode_wide().any(|unit: u16| special.contains(&unit)) {
        line.extend(part.encode_wide());
        return;
    }
    let mut slashes: usize = 0;
    line.push(QUOTE);
    for unit in part.encode_wide() {
        if unit == QUOTE {
            line.extend(repeat_n(BACKSLASH, slashes + 1));
        }
        slashes = if unit == BACKSLASH { slashes + 1 } else { 0 };
        line.push(unit);
    }
    line.extend(repeat_n(BACKSLASH, slashes));
    line.push(QUOTE);
}

/// Builds a sorted environment block with the allowed variables, the home of the command and
/// the extra variables of the policy.
pub fn environment(policy: &Policy, home: &Path) -> Vec<u16> {
    let mut variables: BTreeMap<&str, OsString> = BTreeMap::new();
    for name in &policy.env {
        let Some(value): Option<OsString> = var_os(name) else {
            continue;
        };
        variables.insert(name, value);
    }
    for name in HOME {
        variables.insert(name, home.into());
    }
    for (name, value) in &policy.variables {
        variables.insert(name, value.clone());
    }

    let mut block: Vec<u16> = Vec::new();
    for (name, value) in variables {
        block.extend(name.encode_utf16());
        block.push(b'=' as u16);
        block.extend(value.encode_wide());
        block.push(0);
    }
    block.push(0);
    block
}
