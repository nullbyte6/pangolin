//! Bottom bar with the keys available on the current screen.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
};

use super::Component;
use crate::tui::theme::Theme;

/// A key and the description of what it does.
pub struct Hint {
    /// Key as shown to the user.
    pub key: &'static str,
    /// Short description of the effect.
    pub label: &'static str,
}

/// Bottom bar of the interface.
pub struct Footer<'a> {
    /// Hints to display, from left to right.
    hints: &'a [Hint],
}

impl<'a> Footer<'a> {
    /// Creates a footer with the given hints.
    pub fn new(hints: &'a [Hint]) -> Self {
        Self { hints }
    }
}

impl Component for Footer<'_> {
    /// Draws every hint on a single line.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let spans: Vec<Span> = self
            .hints
            .iter()
            .flat_map(|hint: &Hint| {
                [
                    Span::styled(format!(" {} ", hint.key), theme.accent),
                    Span::styled(format!("{} ", hint.label), theme.muted),
                ]
            })
            .collect();
        frame.render_widget(Line::from(spans), area);
    }
}
