//! Access to a persistent profile.

use zeroize::Zeroizing;

/// Text that is erased from memory when it is no longer needed.
pub type Password = Zeroizing<String>;

/// Profile that a command uses and the password that opens it.
pub struct Account {
    /// Name of the profile.
    pub name: String,
    /// Password typed by the user.
    pub password: Password,
}
