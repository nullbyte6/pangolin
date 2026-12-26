//! Full views of the application and the contract they share.

mod help;
mod home;
mod launch;
mod palette;
mod passwd;
mod password;
mod review;
mod session;

pub use help::HelpScreen;
pub use home::HomeScreen;
pub use launch::LaunchScreen;
pub use palette::PaletteScreen;
pub use passwd::PasswdScreen;
pub use password::PasswordScreen;
pub use review::ReviewScreen;
pub use session::SessionScreen;

use ratatui::{crossterm::event::KeyEvent, layout::Rect};

use super::{
    action::Action,
    component::{Component, Hint},
};

/// A component that fills the body of the interface and reacts to the keyboard.
pub trait Screen: Component {
    /// Title shown in the header.
    fn title(&self) -> &str;

    /// Keys shown in the footer.
    fn hints(&self) -> &[Hint];

    /// Returns whether the screen also wants the global keys. By default it does not.
    fn captures(&self) -> bool {
        false
    }

    /// Runs before every draw with the area that the screen will have. By default does nothing.
    fn update(&mut self, _area: Rect) {}

    /// Handles a key press and returns what the application must do next.
    fn on_key(&mut self, key: KeyEvent) -> Action;
}
