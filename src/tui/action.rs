//! Messages that screens send back to the application.

use super::screen::Screen;

/// What the application must do after a screen handles a key.
pub enum Action {
    /// Nothing to do.
    None,
    /// Open a new screen on top of the current one.
    Open(Box<dyn Screen>),
    /// Open a new screen in place of the current one.
    Replace(Box<dyn Screen>),
    /// Close the current screen and return to the previous one.
    Back,
    /// Exit the application.
    Quit,
}
