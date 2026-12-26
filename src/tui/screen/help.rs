//! Help screen with a short description of the application.

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::Rect,
    widgets::{Block, BorderType, Paragraph, Wrap},
};

use super::Screen;
use crate::tui::{
    action::Action,
    component::{Component, Hint},
    theme::Theme,
};

/// Explains what the application does and its global keys.
pub struct HelpScreen;

impl Component for HelpScreen {
    /// Draws the help text inside a bordered block.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let block: Block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme.border);
        let text: &str = "Run untrusted commands and AI agents in a lightweight sandbox.\n\n\
                    By default a program cannot see your files, your secrets or the network. \
                    You choose what to share before it starts, and everything is withdrawn when it ends.\n\n\
                    A pangolin.toml file in the current folder fills the form with its permissions, \
                    once you approve them.\n\n\
                    While a program runs it receives every key. Press Ctrl+Q to kill it.\n\n\
                    Press Ctrl+C on any other screen to quit.";
        let body: Paragraph = Paragraph::new(text)
            .style(theme.text)
            .wrap(Wrap { trim: true })
            .block(block);

        frame.render_widget(body, area);
    }
}

impl Screen for HelpScreen {
    /// Returns the screen title.
    fn title(&self) -> &str {
        "help"
    }

    /// Returns the keys handled by this screen.
    fn hints(&self) -> &[Hint] {
        &[Hint {
            key: "esc",
            label: "back",
        }]
    }

    /// Returns to the previous screen on escape.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => Action::Back,
            _ => Action::None,
        }
    }
}
