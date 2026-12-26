//! Top bar with the application name and the current screen title.

use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
};

use super::Component;
use crate::tui::theme::Theme;

/// Top bar of the interface.
pub struct Header<'a> {
    /// Title of the current screen.
    title: &'a str,
}

impl<'a> Header<'a> {
    /// Creates a header for the given screen title.
    pub fn new(title: &'a str) -> Self {
        Self { title }
    }
}

impl Component for Header<'_> {
    /// Draws the application name followed by the screen title.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let line: Line = Line::from(vec![
            Span::styled(" pangolin", theme.accent),
            Span::styled(" / ", theme.muted),
            Span::styled(self.title, theme.text),
        ]);
        frame.render_widget(line, area);
    }
}
