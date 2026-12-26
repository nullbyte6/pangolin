//! Landing screen of the application.

use std::rc::Rc;

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Rect},
    text::Line,
    widgets::{Block, BorderType, Paragraph},
};

use super::{HelpScreen, LaunchScreen, PasswdScreen, Screen};
use crate::{
    sandbox::Sandbox,
    tui::{
        action::Action,
        component::{Component, Hint},
        theme::Theme,
    },
};

/// First screen the user sees.
pub struct HomeScreen {
    /// Sandbox for the commands of the user.
    sandbox: Rc<dyn Sandbox>,
}

impl HomeScreen {
    /// Creates the screen for the given sandbox.
    pub fn new(sandbox: Rc<dyn Sandbox>) -> Self {
        Self { sandbox }
    }
}

impl Component for HomeScreen {
    /// Draws the name and tagline centered inside a bordered block.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let block: Block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme.border);
        let text: Vec<Line> = vec![
            Line::styled("pangolin", theme.accent),
            Line::styled("Curl up before you run", theme.muted),
        ];
        let body: Rect = block
            .inner(area)
            .centered_vertically(Constraint::Length(text.len() as u16));

        frame.render_widget(block, area);
        frame.render_widget(Paragraph::new(text).centered(), body);
    }
}

impl Screen for HomeScreen {
    /// Returns the screen title.
    fn title(&self) -> &str {
        "home"
    }

    /// Returns the keys handled by this screen.
    fn hints(&self) -> &[Hint] {
        &[
            Hint {
                key: "enter",
                label: "new sandbox",
            },
            Hint {
                key: "p",
                label: "change password",
            },
            Hint {
                key: "?",
                label: "help",
            },
            Hint {
                key: "q",
                label: "quit",
            },
        ]
    }

    /// Opens one of the forms or the help, or quits.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Enter => Action::Open(Box::new(LaunchScreen::new(Rc::clone(&self.sandbox)))),
            KeyCode::Char('p') => {
                Action::Open(Box::new(PasswdScreen::new(Rc::clone(&self.sandbox))))
            }
            KeyCode::Char('?') => Action::Open(Box::new(HelpScreen)),
            KeyCode::Char('q') => Action::Quit,
            _ => Action::None,
        }
    }
}
