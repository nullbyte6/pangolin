//! Drawable pieces of the interface and the contract they share.

mod emulator;
mod footer;
mod header;
mod input;

pub use emulator::Emulator;
pub use footer::{Footer, Hint};
pub use header::Header;
pub use input::Input;

use ratatui::{Frame, layout::Rect};

use super::theme::Theme;

/// Anything that can draw itself inside an area of the terminal.
pub trait Component {
    /// Draws the component in the given area.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme);
}
