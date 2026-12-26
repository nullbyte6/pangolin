//! Searchable list with every command of the interface.

use std::rc::Rc;

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Padding, Paragraph},
};

use super::Screen;
use crate::{
    sandbox::Sandbox,
    tui::{
        action::Action,
        component::{Component, Hint, Input},
        shortcut::{SHORTCUTS, Shortcut},
        theme::Theme,
    },
};

/// Lets the user find a command by typing and start it.
pub struct PaletteScreen {
    /// Sandbox for the commands that need it.
    sandbox: Rc<dyn Sandbox>,
    /// Text to search.
    search: Input,
    /// Position of the selected command among the ones found.
    selected: usize,
}

impl PaletteScreen {
    /// Creates a palette that shows every command.
    pub fn new(sandbox: Rc<dyn Sandbox>) -> Self {
        let mut search: Input = Input::new("Search");
        search.focus(true);
        Self {
            sandbox,
            search,
            selected: 0,
        }
    }

    /// Returns the commands that match the search.
    fn found(&self) -> Vec<&'static Shortcut> {
        let text: String = self.search.value().trim().to_lowercase();
        SHORTCUTS
            .iter()
            .filter(|shortcut: &&Shortcut| shortcut.matches(&text))
            .collect()
    }

    /// Moves the selection, going around the ends.
    fn advance(&mut self, forward: bool) {
        let count: usize = self.found().len();
        if count > 0 {
            let steps: usize = if forward { 1 } else { count - 1 };
            self.selected = (self.selected + steps) % count;
        }
    }

    /// Starts the selected command in place of the palette.
    fn submit(&self) -> Action {
        let found: Vec<&Shortcut> = self.found();
        let Some(shortcut): Option<&&Shortcut> = found.get(self.selected) else {
            return Action::None;
        };
        match (shortcut.run)(&self.sandbox) {
            Action::Open(screen) => Action::Replace(screen),
            action => action,
        }
    }
}

impl Component for PaletteScreen {
    /// Draws the search and the commands found.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let block: Block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme.border)
            .padding(Padding::uniform(1));
        let [search, _, list]: [Rect; 3] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(block.inner(area));
        frame.render_widget(block, area);
        self.search.draw(frame, search, theme);

        let mut lines: Vec<Line> = self
            .found()
            .into_iter()
            .enumerate()
            .map(|(index, shortcut): (usize, &Shortcut)| {
                let (mark, style): (&str, Style) = if index == self.selected {
                    (">", theme.accent)
                } else {
                    (" ", theme.text)
                };
                Line::from(vec![
                    Span::styled(format!("{mark} {:<16}", shortcut.name), style),
                    Span::styled(format!("{:<7}", shortcut.key), theme.accent),
                    Span::styled(shortcut.description, theme.muted),
                ])
            })
            .collect();
        if lines.is_empty() {
            lines.push(Line::styled("No commands found", theme.muted));
        }
        frame.render_widget(Paragraph::new(lines), list);
    }
}

impl Screen for PaletteScreen {
    /// Returns the screen title.
    fn title(&self) -> &str {
        "commands"
    }

    /// Returns the keys handled by this screen.
    fn hints(&self) -> &[Hint] {
        &[
            Hint {
                key: "up/down",
                label: "select",
            },
            Hint {
                key: "enter",
                label: "open",
            },
            Hint {
                key: "esc",
                label: "back",
            },
        ]
    }

    /// Moves the selection, starts a command or edits the search.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => return Action::Back,
            KeyCode::Enter => return self.submit(),
            KeyCode::Down | KeyCode::Tab => self.advance(true),
            KeyCode::Up | KeyCode::BackTab => self.advance(false),
            _ => {
                self.search.on_key(key);
                self.selected = 0;
            }
        }
        Action::None
    }
}
