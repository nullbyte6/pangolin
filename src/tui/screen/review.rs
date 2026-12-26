//! Question to approve the permissions of a project.

use std::{io::Error, rc::Rc};

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::Line,
    widgets::{Block, BorderType, Padding, Paragraph, Wrap},
};

use super::{LaunchScreen, Screen};
use crate::{
    project::{FILE, Project},
    sandbox::Sandbox,
    tui::{
        action::Action,
        component::{Component, Hint},
        theme::Theme,
    },
};

/// Width of a small window, used to estimate how many rows the permissions may take.
const NARROW: usize = 40;

/// Shows what a project asks for before using it to fill the form.
pub struct ReviewScreen {
    /// Sandbox for the form.
    sandbox: Rc<dyn Sandbox>,
    /// Project that waits for the answer.
    project: Project,
    /// Lines hidden above the visible ones.
    scroll: u16,
    /// Problem with the last attempt.
    error: Option<String>,
}

impl ReviewScreen {
    /// Creates the question for a project.
    pub fn new(sandbox: Rc<dyn Sandbox>, project: Project) -> Self {
        Self {
            sandbox,
            project,
            scroll: 0,
            error: None,
        }
    }

    /// Remembers the approval and opens the form with the permissions.
    fn approve(&mut self) -> Action {
        let result: Result<(), Error> = self.project.approve();
        match result {
            Ok(()) => Action::Replace(Box::new(LaunchScreen::configured(
                Rc::clone(&self.sandbox),
                &self.project,
            ))),
            Err(error) => {
                self.error = Some(error.to_string());
                Action::None
            }
        }
    }
}

impl Component for ReviewScreen {
    /// Draws the permissions and the explanation or the error.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let block: Block = Block::bordered()
            .title(Line::styled(format!(" {FILE} "), theme.accent))
            .border_type(BorderType::Rounded)
            .border_style(theme.border)
            .padding(Padding::uniform(1));
        let [question, _, list, _, message]: [Rect; 5] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Min(1),
            Constraint::Length(1),
            Constraint::Length(1),
        ])
        .areas(block.inner(area));
        frame.render_widget(block, area);
        frame.render_widget(
            Line::styled(
                "The file is new or has changed. Allow these permissions?",
                theme.text,
            ),
            question,
        );
        let lines: Vec<Line> = self
            .project
            .describe()
            .into_iter()
            .map(|line: String| Line::styled(line, theme.accent))
            .collect();
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .scroll((self.scroll, 0)),
            list,
        );
        let text: Line = self.error.as_ref().map_or_else(
            || Line::styled("Say no if you do not trust this project.", theme.muted),
            |error: &String| Line::styled(error.as_str(), theme.danger),
        );
        frame.render_widget(text, message);
    }
}

impl Screen for ReviewScreen {
    /// Returns the screen title.
    fn title(&self) -> &str {
        "review permissions"
    }

    /// Returns the keys handled by this screen.
    fn hints(&self) -> &[Hint] {
        &[
            Hint {
                key: "y",
                label: "allow",
            },
            Hint {
                key: "n",
                label: "empty form",
            },
            Hint {
                key: "up/down",
                label: "scroll",
            },
            Hint {
                key: "esc",
                label: "back",
            },
        ]
    }

    /// Answers the question or moves through the permissions.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => return Action::Back,
            KeyCode::Char('y') => return self.approve(),
            KeyCode::Char('n') => {
                return Action::Replace(Box::new(LaunchScreen::new(Rc::clone(&self.sandbox))));
            }
            KeyCode::Up => self.scroll = self.scroll.saturating_sub(1),
            KeyCode::Down => {
                let rows: usize = self
                    .project
                    .describe()
                    .iter()
                    .map(|line: &String| 1 + line.len() / NARROW)
                    .sum();
                self.scroll = (self.scroll + 1).min(rows as u16);
            }
            _ => {}
        }
        Action::None
    }
}
