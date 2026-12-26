//! Landing screen of the application.

use std::rc::Rc;

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Rect},
    text::Line,
    widgets::{Block, BorderType, Paragraph},
};

use super::{PaletteScreen, Screen};
use crate::{
    sandbox::Sandbox,
    tui::{
        action::Action,
        component::{Component, Hint},
        shortcut::{SHORTCUTS, Shortcut},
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
                key: "k",
                label: "commands",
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

    /// Opens the palette or starts the command of the key.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        if key.code == KeyCode::Char('k') {
            return Action::Open(Box::new(PaletteScreen::new(Rc::clone(&self.sandbox))));
        }
        SHORTCUTS
            .iter()
            .find(|shortcut: &&Shortcut| shortcut.code == key.code)
            .map_or(Action::None, |shortcut: &Shortcut| {
                (shortcut.run)(&self.sandbox)
            })
    }
}
