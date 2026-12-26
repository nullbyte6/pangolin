//! Full views of the application and the contract they share.

mod help;
mod home;

pub use help::HelpScreen;
pub use home::HomeScreen;

use ratatui::crossterm::event::KeyEvent;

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

    /// Handles a key press and returns what the application must do next.
    fn on_key(&mut self, key: KeyEvent) -> Action;
}
