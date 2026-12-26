//! Color palette and styles shared by the whole interface.

use ratatui::style::{Color, Modifier, Style};

/// Styles that components use to draw themselves.
pub struct Theme {
    /// Regular text.
    pub text: Style,
    /// Secondary text.
    pub muted: Style,
    /// Highlighted text, such as titles and keys.
    pub accent: Style,
    /// Errors.
    pub danger: Style,
    /// Borders of blocks.
    pub border: Style,
}

impl Default for Theme {
    /// Builds the default earthy palette.
    fn default() -> Self {
        let bronze: Color = Color::Rgb(205, 145, 85);
        Self {
            text: Style::new(),
            muted: Style::new().fg(Color::DarkGray),
            accent: Style::new().fg(bronze).add_modifier(Modifier::BOLD),
            danger: Style::new().fg(Color::Red),
            border: Style::new().fg(bronze),
        }
    }
}
