//! Text field of a form.

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::Line,
};

use super::Component;
use crate::{sandbox::Password, tui::theme::Theme};

/// Width of the labels.
const LABEL: u16 = 18;
/// Memory reserved from the start, so that typing does not leave copies of a password.
const CAPACITY: usize = 256;

/// Line of text that the user can edit.
pub struct Input {
    /// Name of the field.
    label: &'static str,
    /// Content, erased from memory at the end because it may be a password.
    value: Password,
    /// Whether the content is hidden.
    masked: bool,
    /// Position of the cursor, in characters.
    cursor: usize,
    /// Whether the field receives the keyboard.
    focused: bool,
}

impl Input {
    /// Creates an empty field.
    pub fn new(label: &'static str) -> Self {
        Self {
            label,
            value: Password::new(String::with_capacity(CAPACITY)),
            masked: false,
            cursor: 0,
            focused: false,
        }
    }

    /// Creates an empty field that does not show its content.
    pub fn password(label: &'static str) -> Self {
        Self {
            masked: true,
            ..Self::new(label)
        }
    }

    /// Returns the content.
    pub fn value(&self) -> &Password {
        &self.value
    }

    /// Replaces the content and puts the cursor at the end.
    pub fn set(&mut self, value: &str) {
        self.value.clear();
        self.value.push_str(value);
        self.cursor = value.chars().count();
    }

    /// Gives or takes the keyboard.
    pub fn focus(&mut self, focused: bool) {
        self.focused = focused;
    }

    /// Edits the content.
    pub fn on_key(&mut self, key: KeyEvent) {
        let count: usize = self.value.chars().count();
        let control: bool = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Char(character) if !control => {
                let index: usize = self.index();
                self.value.insert(index, character);
                self.cursor += 1;
            }
            KeyCode::Backspace if self.cursor > 0 => {
                self.cursor -= 1;
                let index: usize = self.index();
                self.value.remove(index);
            }
            KeyCode::Delete if self.cursor < count => {
                let index: usize = self.index();
                self.value.remove(index);
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(count),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = count,
            _ => {}
        }
    }

    /// Converts the position of the cursor to bytes.
    fn index(&self) -> usize {
        self.value
            .char_indices()
            .nth(self.cursor)
            .map_or(self.value.len(), |(index, _): (usize, char)| index)
    }
}

impl Component for Input {
    /// Draws the label and the part of the content around the cursor.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let [label, field]: [Rect; 2] =
            Layout::horizontal([Constraint::Length(LABEL), Constraint::Min(1)]).areas(area);
        let hidden: usize = (self.cursor + 1).saturating_sub(field.width as usize);
        let text: String = self
            .value
            .chars()
            .skip(hidden)
            .map(|character: char| if self.masked { '•' } else { character })
            .collect();
        let before: String = text.chars().take(self.cursor - hidden).collect();
        let column: u16 = Line::from(before).width() as u16;

        let style: Style = if self.focused {
            theme.accent
        } else {
            theme.muted
        };
        frame.render_widget(Line::styled(self.label, style), label);
        frame.render_widget(Line::styled(text, theme.text), field);
        if self.focused && column < field.width {
            frame.set_cursor_position((field.x + column, field.y));
        }
    }
}
