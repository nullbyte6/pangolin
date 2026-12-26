//! Record of the permissions that the user accepted for each project.

use std::{
    collections::BTreeMap,
    fs::{create_dir_all, read_to_string, rename, write},
    io::{Error, ErrorKind, Result},
    path::{Path, PathBuf},
};

use toml::{from_str, to_string};

use crate::storage::root;

/// Name of the record. It has a dot, so it never matches the name of a profile.
const FILE: &str = "approved.toml";

/// Accepted permissions, in words, by the folder of the project.
///
/// The record is outside the projects, so a sandboxed program cannot approve itself.
pub struct Approvals {
    /// Location of the record.
    file: PathBuf,
    /// Content of the record.
    entries: BTreeMap<String, String>,
}

impl Approvals {
    /// Reads the record, which is empty until something is approved.
    pub fn load() -> Result<Self> {
        let file: PathBuf = root()?.join(FILE);
        let text: String = match read_to_string(&file) {
            Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
            result => result?,
        };
        let entries: BTreeMap<String, String> = from_str(&text).map_err(|_| {
            Error::new(
                ErrorKind::InvalidData,
                format!("{}: the file is damaged", file.display()),
            )
        })?;
        Ok(Self { file, entries })
    }

    /// Returns whether the user accepted exactly these permissions for a project.
    pub fn contains(&self, project: &Path, permissions: &str) -> bool {
        self.entries
            .get(&Self::key(project))
            .is_some_and(|accepted: &String| accepted == permissions)
    }

    /// Accepts the permissions of a project in place of the previous ones.
    pub fn insert(&mut self, project: &Path, permissions: String) -> Result<()> {
        self.entries.insert(Self::key(project), permissions);
        let text: String = to_string(&self.entries).map_err(Error::other)?;
        create_dir_all(root()?)?;
        let partial: PathBuf = self.file.with_added_extension("tmp");
        write(&partial, text)?;
        rename(partial, &self.file)
    }

    /// Converts the folder of a project to text.
    fn key(project: &Path) -> String {
        project.to_string_lossy().into_owned()
    }
}
