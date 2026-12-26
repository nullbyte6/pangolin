//! Encrypted files that keep the content of a folder.

use std::{
    fs::{File, read, read_dir, rename, symlink_metadata},
    io::{Result, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

use tar::{Archive, Builder};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;

use super::cipher::Secret;

/// Stores a folder in an encrypted file, replacing it only when the new one is complete.
pub fn save(folder: &Path, file: &Path, secret: &Secret) -> Result<()> {
    replace(file, &secret.encrypt(&pack(folder)?)?)
}

/// Encrypts a file again with another password. The content never reaches the disk readable.
pub fn reseal(file: &Path, old: &Secret, new: &Secret) -> Result<()> {
    let data: Vec<u8> = old.decrypt(&read(file)?)?;
    replace(file, &new.encrypt(&data)?)
}

/// Writes a file so that it always has either the old content or the new one.
fn replace(file: &Path, data: &[u8]) -> Result<()> {
    let partial: PathBuf = file.with_added_extension("tmp");
    let mut output: File = File::create(&partial)?;
    output.write_all(data)?;
    output.sync_all()?;
    drop(output);
    rename(partial, file)
}

/// Restores the content of an encrypted file into an empty folder.
pub fn load(file: &Path, folder: &Path, secret: &Secret) -> Result<()> {
    let data: Vec<u8> = secret.decrypt(&read(file)?)?;
    Archive::new(data.as_slice()).unpack(folder)
}

/// Returns whether a path is a link of any kind, without following it.
pub fn is_link(path: &Path) -> Result<bool> {
    let attributes: u32 = symlink_metadata(path)?.file_attributes();
    Ok(attributes & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0)
}

/// Joins the content of a folder into a single block.
///
/// Links are left out. The folder belongs to an untrusted command, and following a link
/// would copy files that the command cannot read into a place where it can.
fn pack(folder: &Path) -> Result<Vec<u8>> {
    let mut builder: Builder<Vec<u8>> = Builder::new(Vec::new());
    builder.follow_symlinks(false);
    let mut pending: Vec<PathBuf> = vec![PathBuf::new()];
    while let Some(relative) = pending.pop() {
        for entry in read_dir(folder.join(&relative))? {
            let name: PathBuf = relative.join(entry?.file_name());
            let path: PathBuf = folder.join(&name);
            if is_link(&path)? {
                continue;
            }
            if path.is_dir() {
                builder.append_dir(&name, &path)?;
                pending.push(name);
            } else {
                builder.append_path_with_name(&path, &name)?;
            }
        }
    }
    builder.into_inner()
}
