//! Question for the password of a profile.

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::Line,
    widgets::{Block, BorderType, Padding},
};

use super::{Screen, SessionScreen};
use crate::{
    sandbox::Account,
    tui::{
        action::Action,
        component::{Component, Hint, Input},
        theme::Theme,
    },
};

/// Asks for a password, twice if the profile is new, and then starts the session.
pub struct PasswordScreen {
    /// Name of the profile.
    name: String,
    /// One field, or two for a new profile.
    fields: Vec<Input>,
    /// Field that receives the keyboard.
    focus: usize,
    /// Session that waits for the password.
    session: Option<SessionScreen>,
    /// Problem with the last attempt.
    error: Option<&'static str>,
}

impl PasswordScreen {
    /// Creates the question for a profile.
    pub fn new(name: String, exists: bool, session: SessionScreen) -> Self {
        let mut fields: Vec<Input> = if exists {
            vec![Input::password("Password")]
        } else {
            vec![
                Input::password("New password"),
                Input::password("Repeat it"),
            ]
        };
        fields[0].focus(true);
        Self {
            name,
            fields,
            focus: 0,
            session: Some(session),
            error: None,
        }
    }

    /// Moves the keyboard to a field.
    fn select(&mut self, focus: usize) {
        self.focus = focus;
        for (index, field) in self.fields.iter_mut().enumerate() {
            field.focus(index == focus);
        }
    }

    /// Goes to the next field or starts the session.
    fn submit(&mut self) -> Action {
        if self.focus + 1 < self.fields.len() {
            self.select(self.focus + 1);
            return Action::None;
        }
        if self
            .fields
            .iter()
            .any(|field: &Input| field.value() != self.fields[0].value())
        {
            self.error = Some("The passwords do not match");
            return Action::None;
        }
        let Some(mut session): Option<SessionScreen> = self.session.take() else {
            return Action::Back;
        };
        session.log_in(Account {
            name: self.name.clone(),
            password: self.fields[0].value().clone(),
        });
        Action::Replace(Box::new(session))
    }
}

impl Component for PasswordScreen {
    /// Draws the fields and a warning or the error.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let block: Block = Block::bordered()
            .title(Line::styled(
                format!(" profile {} ", self.name),
                theme.accent,
            ))
            .border_type(BorderType::Rounded)
            .border_style(theme.border)
            .padding(Padding::uniform(1));
        let [first, second, _, message]: [Rect; 4] =
            Layout::vertical([Constraint::Length(1); 4]).areas(block.inner(area));
        frame.render_widget(block, area);
        for (field, row) in self.fields.iter().zip([first, second]) {
            field.draw(frame, row, theme);
        }
        let text: Line = match self.error {
            Some(error) => Line::styled(error, theme.danger),
            None => Line::styled(
                "It cannot be recovered. Never type it inside a running program.",
                theme.muted,
            ),
        };
        frame.render_widget(text, message);
    }
}

impl Screen for PasswordScreen {
    /// Returns the screen title.
    fn title(&self) -> &str {
        "password"
    }

    /// Returns the keys handled by this screen.
    fn hints(&self) -> &[Hint] {
        &[
            Hint {
                key: "enter",
                label: "continue",
            },
            Hint {
                key: "esc",
                label: "back",
            },
        ]
    }

    /// Moves between fields, continues or edits the current field.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => return Action::Back,
            KeyCode::Enter => return self.submit(),
            KeyCode::Tab | KeyCode::Down | KeyCode::BackTab | KeyCode::Up => {
                self.select((self.focus + 1) % self.fields.len());
            }
            _ => {
                self.error = None;
                self.fields[self.focus].on_key(key);
            }
        }
        Action::None
    }
}
