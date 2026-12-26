//! Form to change the password of a profile.

use std::{
    io::{Error, ErrorKind, Result},
    rc::Rc,
};

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    text::Line,
    widgets::{Block, BorderType, Padding},
};

use super::Screen;
use crate::{
    sandbox::{Account, Password, Sandbox},
    tui::{
        action::Action,
        component::{Component, Hint, Input},
        theme::Theme,
    },
};

/// Position of the name of the profile among the fields.
const PROFILE: usize = 0;
/// Position of the current password among the fields.
const CURRENT: usize = 1;
/// Position of the new password among the fields.
const NEW: usize = 2;
/// Position of the repeated password among the fields.
const REPEATED: usize = 3;
/// Number of fields.
const COUNT: usize = 4;

/// Asks for a profile, its password and a new one, and changes it.
pub struct PasswdScreen {
    /// Sandbox that keeps the profiles.
    sandbox: Rc<dyn Sandbox>,
    /// Text fields.
    fields: [Input; COUNT],
    /// Field that receives the keyboard.
    focus: usize,
    /// Result of the last attempt.
    result: Option<Result<()>>,
}

impl PasswdScreen {
    /// Creates an empty form.
    pub fn new(sandbox: Rc<dyn Sandbox>) -> Self {
        let mut screen: Self = Self {
            sandbox,
            fields: Self::empty(),
            focus: PROFILE,
            result: None,
        };
        screen.select(PROFILE);
        screen
    }

    /// Creates the fields without content.
    fn empty() -> [Input; COUNT] {
        [
            Input::new("Profile"),
            Input::password("Current password"),
            Input::password("New password"),
            Input::password("Repeat it"),
        ]
    }

    /// Moves the keyboard to a field.
    fn select(&mut self, focus: usize) {
        self.focus = focus;
        for (index, field) in self.fields.iter_mut().enumerate() {
            field.focus(index == focus);
        }
    }

    /// Goes to the next field or changes the password, and then forgets what was typed.
    fn submit(&mut self) {
        if self.focus < REPEATED {
            self.select(self.focus + 1);
            return;
        }
        let result: Result<()> = self.change();
        if result.is_ok() {
            self.fields = Self::empty();
            self.select(PROFILE);
        }
        self.result = Some(result);
    }

    /// Checks the form and changes the password.
    fn change(&self) -> Result<()> {
        let name: &str = self.fields[PROFILE].value().trim();
        if !self.sandbox.has_profile(name)? {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!("the profile '{name}' does not exist"),
            ));
        }
        let password: &Password = self.fields[NEW].value();
        if password != self.fields[REPEATED].value() {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "the passwords do not match",
            ));
        }
        let account: Account = Account {
            name: name.to_owned(),
            password: self.fields[CURRENT].value().clone(),
        };
        self.sandbox.change_password(&account, password)
    }
}

impl Component for PasswdScreen {
    /// Draws the fields and a warning or the result.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let block: Block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme.border)
            .padding(Padding::uniform(1));
        let [profile, current, new, repeated, _, message]: [Rect; 6] =
            Layout::vertical([Constraint::Length(1); 6]).areas(block.inner(area));
        frame.render_widget(block, area);
        for (field, row) in self.fields.iter().zip([profile, current, new, repeated]) {
            field.draw(frame, row, theme);
        }
        let text: Line = match &self.result {
            Some(Ok(())) => Line::styled("Password changed", theme.accent),
            Some(Err(error)) => Line::styled(error.to_string(), theme.danger),
            None => Line::styled(
                "The content of the profile is kept. A forgotten password cannot be recovered.",
                theme.muted,
            ),
        };
        frame.render_widget(text, message);
    }
}

impl Screen for PasswdScreen {
    /// Returns the screen title.
    fn title(&self) -> &str {
        "change password"
    }

    /// Returns the keys handled by this screen.
    fn hints(&self) -> &[Hint] {
        &[
            Hint {
                key: "tab",
                label: "next",
            },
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
            KeyCode::Enter => self.submit(),
            KeyCode::Tab | KeyCode::Down => self.select((self.focus + 1) % COUNT),
            KeyCode::BackTab | KeyCode::Up => self.select((self.focus + COUNT - 1) % COUNT),
            _ => {
                self.result = None;
                self.fields[self.focus].on_key(key);
            }
        }
        Action::None
    }
}
