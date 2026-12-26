//! Permissions and limits applied to a sandboxed command.

use std::{collections::BTreeMap, ffi::OsString, path::PathBuf};

use super::Account;

/// What a command may use. The default grants as little as possible.
pub struct Policy {
    /// Whether outgoing internet connections are allowed.
    pub network: bool,
    /// Folder of the user that the command can read and modify, or `None` to share nothing.
    pub workspace: Option<PathBuf>,
    /// Folders of the user that the command can read and run programs from, but not modify.
    pub read: Vec<PathBuf>,
    /// Persistent home and its password, or `None` to use one that is deleted at the end.
    pub profile: Option<Account>,
    /// Maximum memory in bytes for the command and all its children.
    pub memory: usize,
    /// Maximum number of processes alive at once.
    pub processes: u32,
    /// Names of the environment variables the command can see. The rest are hidden.
    pub env: Vec<&'static str>,
    /// Values of extra variables by name, in uppercase. They replace any other value.
    pub variables: BTreeMap<String, OsString>,
}

impl Default for Policy {
    /// Denies the network and the user's files, caps memory at 2 GiB and hides variables that may hold secrets.
    fn default() -> Self {
        Self {
            network: false,
            workspace: None,
            read: Vec::new(),
            profile: None,
            memory: 2 * 1024 * 1024 * 1024,
            processes: 64,
            env: vec![
                "COMSPEC",
                "LOCALAPPDATA",
                "NUMBER_OF_PROCESSORS",
                "OS",
                "PATH",
                "PATHEXT",
                "PROCESSOR_ARCHITECTURE",
                "SYSTEMDRIVE",
                "SYSTEMROOT",
                "WINDIR",
            ],
            variables: BTreeMap::new(),
        }
    }
}
