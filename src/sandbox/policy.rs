//! Permissions and limits applied to a sandboxed command.

/// What a command may use. The default grants as little as possible.
pub struct Policy {
    /// Whether outgoing internet connections are allowed.
    pub network: bool,
    /// Maximum memory in bytes for the command and all its children.
    pub memory: usize,
    /// Maximum number of processes alive at once.
    pub processes: u32,
    /// Names of the environment variables the command can see. The rest are hidden.
    pub env: Vec<&'static str>,
}

impl Default for Policy {
    /// Denies the network, caps memory at 2 GiB and hides variables that may hold secrets.
    fn default() -> Self {
        Self {
            network: false,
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
        }
    }
}
