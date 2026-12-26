//! Temporary access of a container to one folder of the user.

use std::{
    env::var_os,
    ffi::OsString,
    fs::canonicalize,
    io::{Error, ErrorKind, Result},
    path::{Display, Path, PathBuf},
    ptr::null_mut,
};

use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::{
            ACL,
            Authorization::{
                ACCESS_MODE, EXPLICIT_ACCESS_W, GRANT_ACCESS, GetNamedSecurityInfoW, REVOKE_ACCESS,
                SE_FILE_OBJECT, SetEntriesInAclW, SetNamedSecurityInfoW, TRUSTEE_IS_SID, TRUSTEE_W,
            },
            CopySid, DACL_SECURITY_INFORMATION, GetLengthSid, PSECURITY_DESCRIPTOR, PSID,
            SUB_CONTAINERS_AND_OBJECTS_INHERIT,
        },
        Storage::FileSystem::{
            DELETE, FILE_ACCESS_RIGHTS, FILE_GENERIC_EXECUTE, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
        },
    },
    core::{HSTRING, PWSTR, Result as WindowsResult},
};

use super::lock::Lock;

/// Prefix of the full paths that the system returns, which many programs do not understand.
const VERBATIM: &str = r"\\?\";

/// What a container can do with a folder.
#[derive(Clone, Copy)]
pub enum Access {
    /// Read files and run programs.
    Read,
    /// The same, plus creating, changing and deleting files.
    Modify,
}

impl Access {
    /// Returns the equivalent system permissions.
    fn rights(self) -> FILE_ACCESS_RIGHTS {
        let read: FILE_ACCESS_RIGHTS = FILE_GENERIC_READ | FILE_GENERIC_EXECUTE;
        match self {
            Self::Read => read,
            Self::Modify => read | FILE_GENERIC_WRITE | DELETE,
        }
    }
}

/// Folder that a container can use until this value is dropped.
pub struct Grant {
    /// Full path of the folder.
    path: PathBuf,
    /// What the container can do.
    access: Access,
    /// Copy of the container identifier.
    sid: Box<[u32]>,
    /// Whether the permission is still in place.
    granted: bool,
}

impl Grant {
    /// Grants the container access to the folder and everything inside it.
    pub fn new(path: &Path, access: Access, sid: PSID) -> Result<Self> {
        let path: PathBuf =
            Self::validate(path).map_err(|error: Error| Self::explain(path, error))?;
        let length: u32 = unsafe { GetLengthSid(sid) };
        let mut copy: Box<[u32]> =
            vec![0; (length as usize).div_ceil(size_of::<u32>())].into_boxed_slice();
        unsafe { CopySid(length, PSID(copy.as_mut_ptr().cast()), sid)? };

        let mut grant: Self = Self {
            path,
            access,
            sid: copy,
            granted: true,
        };
        let result: Result<()> = grant.change(GRANT_ACCESS);
        result.map_err(|error: Error| match error.kind() {
            ErrorKind::PermissionDenied => Self::forbidden(&grant.path),
            _ => Self::explain(&grant.path, error),
        })?;
        Ok(grant)
    }

    /// Returns the full path of the folder.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Removes the access of the container. Does nothing if it was already removed or if the
    /// command deleted the folder.
    pub fn revoke(&mut self) -> Result<()> {
        if self.granted {
            match self.change(REVOKE_ACCESS) {
                Err(error) if error.kind() != ErrorKind::NotFound => {
                    return Err(Self::explain(&self.path, error));
                }
                _ => {}
            }
            self.granted = false;
        }
        Ok(())
    }

    /// Resolves the folder and rejects those that would expose the user's files or a whole drive.
    fn validate(path: &Path) -> Result<PathBuf> {
        let full: PathBuf = canonicalize(path)?;
        let home: Option<OsString> = var_os("USERPROFILE");
        let exposed: bool = home
            .and_then(|home: OsString| canonicalize(home).ok())
            .is_some_and(|home: PathBuf| home.starts_with(&full));
        if !full.is_dir() || full.parent().is_none() || exposed {
            return Err(Self::invalid(
                "only folders can be shared, but not a drive or your home",
            ));
        }
        let text: Option<&str> = full.to_str();
        text.and_then(|text: &str| text.strip_prefix(VERBATIM))
            .filter(|text: &&str| !text.starts_with("UNC"))
            .map(PathBuf::from)
            .ok_or_else(|| Self::invalid("only folders on a local drive can be shared"))
    }

    /// Adds the folder to an error.
    fn explain(path: &Path, error: Error) -> Error {
        Error::new(error.kind(), format!("{}: {error}", path.display()))
    }

    /// Builds the error for a folder whose permissions the user cannot change, with the
    /// command that solves the usual cause. It names the user because the administrator
    /// that runs it may have another account.
    fn forbidden(path: &Path) -> Error {
        let folder: Display = path.display();
        let user: String = var_os("USERNAME").map_or("<your user>".to_owned(), |name: OsString| {
            name.to_string_lossy().into_owned()
        });
        Error::new(
            ErrorKind::PermissionDenied,
            format!(
                "{folder}: Windows does not let you share this folder, usually because it \
                 belongs to another account, such as Administrators.\n\
                 To become its owner, run this in a terminal opened as administrator:\n\n  \
                 icacls \"{folder}\" /setowner \"{user}\" /T /C /Q"
            ),
        )
    }

    /// Builds the error for a folder that cannot be used.
    fn invalid(message: &str) -> Error {
        Error::new(ErrorKind::InvalidInput, message)
    }

    /// Adds or removes the entry of the container, leaving every other permission as it is.
    ///
    /// A folder without a permission list is open to everyone. Adding an entry would create
    /// the list and lock the user out, so that case is rejected.
    fn change(&mut self, mode: ACCESS_MODE) -> Result<()> {
        let _lock: Lock = Lock::new()?;
        let name: HSTRING = HSTRING::from(self.path.as_path());
        let access: EXPLICIT_ACCESS_W = EXPLICIT_ACCESS_W {
            grfAccessPermissions: self.access.rights().0,
            grfAccessMode: mode,
            grfInheritance: SUB_CONTAINERS_AND_OBJECTS_INHERIT,
            Trustee: TRUSTEE_W {
                TrusteeForm: TRUSTEE_IS_SID,
                ptstrName: PWSTR(self.sid.as_mut_ptr().cast()),
                ..Default::default()
            },
        };
        let mut old: *mut ACL = null_mut();
        let mut new: *mut ACL = null_mut();
        let mut descriptor: PSECURITY_DESCRIPTOR = PSECURITY_DESCRIPTOR::default();

        let read: WindowsResult<()> = unsafe {
            GetNamedSecurityInfoW(
                &name,
                SE_FILE_OBJECT,
                DACL_SECURITY_INFORMATION,
                None,
                None,
                Some(&mut old),
                None,
                &mut descriptor,
            )
        }
        .ok();
        read?;
        let result: Result<()> = if old.is_null() {
            Err(Self::invalid("the folder has no permission list"))
        } else {
            unsafe { SetEntriesInAclW(Some(&[access]), Some(old), &mut new) }
                .ok()
                .and_then(|()| {
                    unsafe {
                        SetNamedSecurityInfoW(
                            &name,
                            SE_FILE_OBJECT,
                            DACL_SECURITY_INFORMATION,
                            None,
                            None,
                            Some(new),
                            None,
                        )
                    }
                    .ok()
                })
                .map_err(Error::from)
        };
        unsafe {
            LocalFree(Some(HLOCAL(new.cast())));
            LocalFree(Some(HLOCAL(descriptor.0)));
        }
        result
    }
}

impl Drop for Grant {
    /// Removes the access if nobody did it before.
    fn drop(&mut self) {
        let _: Result<()> = self.revoke();
    }
}
