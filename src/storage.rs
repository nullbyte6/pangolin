//! Place where pangolin keeps its own files.

use std::{
    env::home_dir,
    io::{Error, Result},
    path::PathBuf,
};

/// Folder inside the home of the user.
const FOLDER: &str = ".pangolin";

/// Returns the folder with the files of pangolin, which may not exist yet.
pub fn root() -> Result<PathBuf> {
    home_dir()
        .map(|home: PathBuf| home.join(FOLDER))
        .ok_or_else(|| Error::other("the home of the user is not defined"))
}
