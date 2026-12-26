//! Persistent home folders for sandboxed commands.

use std::{
    env::var_os,
    ffi::OsString,
    fs::{canonicalize, create_dir_all},
    io::{Error, ErrorKind, Result},
    path::PathBuf,
};

/// Folder with all the profiles, inside the home of the user.
const FOLDER: &str = ".pg";
/// Longest profile name.
const LIMIT: usize = 64;

/// Returns the folder of a profile and creates it the first time.
///
/// A command can modify its own folder, so it could try to turn it into a link to another
/// place that the next run would share. The folder is rejected if it leads anywhere else.
pub fn open_home(name: &str) -> Result<PathBuf> {
    let valid: bool = name
        .chars()
        .all(|character: char| character.is_ascii_alphanumeric() || "-_".contains(character));
    if !valid || name.is_empty() || name.len() > LIMIT {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "a profile name can only have letters, numbers, '-' and '_'",
        ));
    }
    let user: OsString =
        var_os("USERPROFILE").ok_or_else(|| Error::other("USERPROFILE is not defined"))?;
    let root: PathBuf = PathBuf::from(user).join(FOLDER);
    create_dir_all(root.join(name))?;

    let expected: PathBuf = canonicalize(&root)?.join(name);
    let actual: PathBuf = canonicalize(&expected)?;
    if !actual
        .as_os_str()
        .eq_ignore_ascii_case(expected.as_os_str())
    {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!("{}: the profile is a link", expected.display()),
        ));
    }
    Ok(actual)
}
