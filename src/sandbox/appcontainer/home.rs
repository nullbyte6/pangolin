//! Persistent home folders for sandboxed commands, encrypted while they are not in use.

use std::{
    env::var_os,
    ffi::OsString,
    fs::{
        File, TryLockError, canonicalize, create_dir, create_dir_all, exists, remove_dir_all,
        rename,
    },
    io::{Error, ErrorKind, Result},
    path::{Path, PathBuf},
    thread::sleep,
    time::Duration,
};

use super::vault::{is_link, load, save};

/// Folder with all the profiles, inside the home of the user.
const FOLDER: &str = ".pangolin";
/// Longest profile name.
const LIMIT: usize = 64;
/// Attempts to move a folder that another program, such as an antivirus, is reading.
const ATTEMPTS: u32 = 40;
/// Time between attempts.
const PAUSE: Duration = Duration::from_millis(50);

/// Home of a profile, readable while this value is alive and encrypted afterwards.
///
/// If pangolin dies before encrypting it, the folder stays and the next run continues with it.
pub struct Home {
    /// Decrypted content.
    folder: PathBuf,
    /// Encrypted content.
    vault: PathBuf,
    /// Name of the folder while it is incomplete: being restored or being deleted.
    partial: PathBuf,
    /// Whether the decrypted content exists.
    open: bool,
    /// Prevents two commands from using the same profile, because one would lose its changes.
    _lock: File,
}

impl Home {
    /// Opens a profile and creates it the first time.
    pub fn new(name: &str) -> Result<Self> {
        Self::validate(name)?;
        let user: OsString =
            var_os("USERPROFILE").ok_or_else(|| Error::other("USERPROFILE is not defined"))?;
        let root: PathBuf = PathBuf::from(user).join(FOLDER);
        create_dir_all(&root)?;
        let root: PathBuf = canonicalize(root)?;

        let mut home: Self = Self {
            folder: root.join(name),
            vault: root.join(format!("{name}.vault")),
            partial: root.join(format!("{name}.tmp")),
            open: false,
            _lock: Self::lock(&root.join(format!("{name}.lock")))?,
        };
        home.restore()?;
        home.open = true;
        Ok(home)
    }

    /// Returns the decrypted folder.
    pub fn path(&self) -> &Path {
        &self.folder
    }

    /// Encrypts the content and deletes the readable copy. Does nothing the second time.
    ///
    /// No command may be using the folder any more. One that deleted it gets an empty home.
    pub fn close(&mut self) -> Result<()> {
        if !self.open {
            return Ok(());
        }
        if !exists(&self.folder)? {
            create_dir(&self.folder)?;
        }
        self.check()?;
        save(&self.folder, &self.vault)?;
        self.discard()?;
        self.open = false;
        Ok(())
    }

    /// Accepts only names that cannot lead to another folder.
    fn validate(name: &str) -> Result<()> {
        let valid: bool = name
            .chars()
            .all(|character: char| character.is_ascii_alphanumeric() || "-_".contains(character));
        if valid && !name.is_empty() && name.len() <= LIMIT {
            return Ok(());
        }
        Err(Error::new(
            ErrorKind::InvalidInput,
            "a profile name can only have letters, numbers, '-' and '_'",
        ))
    }

    /// Takes the profile, or fails if another command has it.
    fn lock(path: &Path) -> Result<File> {
        let file: File = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path)?;
        match file.try_lock() {
            Ok(()) => Ok(file),
            Err(TryLockError::WouldBlock) => Err(Error::new(
                ErrorKind::ResourceBusy,
                "the profile is already in use",
            )),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// Prepares the folder: the one left by an interrupted run, the encrypted one or a new one.
    fn restore(&self) -> Result<()> {
        if exists(&self.partial)? {
            remove_dir_all(&self.partial)?;
        }
        if exists(&self.folder)? {
            return self.check();
        }
        create_dir(&self.partial)?;
        if exists(&self.vault)? {
            load(&self.vault, &self.partial)?;
        }
        Self::rename(&self.partial, &self.folder)
    }

    /// Rejects a folder replaced by a link, which would share or encrypt another place.
    fn check(&self) -> Result<()> {
        if is_link(&self.folder)? {
            return Err(Error::new(
                ErrorKind::InvalidData,
                format!("{}: the profile is a link", self.folder.display()),
            ));
        }
        Ok(())
    }

    /// Deletes the folder. It is renamed first so that a half deleted one is never reused.
    fn discard(&self) -> Result<()> {
        Self::rename(&self.folder, &self.partial)?;
        remove_dir_all(&self.partial)
    }

    /// Renames a folder, waiting for programs that are reading it.
    fn rename(from: &Path, to: &Path) -> Result<()> {
        let mut result: Result<()> = rename(from, to);
        for _ in 0..ATTEMPTS {
            if result.is_ok() {
                break;
            }
            sleep(PAUSE);
            result = rename(from, to);
        }
        result
    }
}

impl Drop for Home {
    /// Encrypts the content if nobody did it before.
    fn drop(&mut self) {
        let _: Result<()> = self.close();
    }
}
