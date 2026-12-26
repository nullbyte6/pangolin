//! Application state and main loop.

use std::io::Result;

use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, read},
    layout::{Constraint, Layout, Rect},
};

use super::{
    action::Action,
    component::{Component, Footer, Header},
    screen::{HomeScreen, Screen},
    theme::Theme,
};

/// Owns the open screens and dispatches events to the active one.
pub struct App {
    /// Open screens; the last one is active. The application ends when it is empty.
    screens: Vec<Box<dyn Screen>>,
    /// Styles used to draw everything.
    theme: Theme,
}

impl App {
    /// Creates the application with the home screen open.
    pub fn new() -> Self {
        Self {
            screens: vec![Box::new(HomeScreen)],
            theme: Theme::default(),
        }
    }

    /// Draws and handles events until no screen is left open.
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.screens.is_empty() {
            terminal.draw(|frame: &mut Frame| self.draw(frame))?;
            self.on_event(read()?);
        }
        Ok(())
    }

    /// Draws the header, the active screen and the footer.
    fn draw(&self, frame: &mut Frame) {
        let Some(screen): Option<&Box<dyn Screen>> = self.screens.last() else {
            return;
        };
        let [top, body, bottom]: [Rect; 3] = Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        Header::new(screen.title()).draw(frame, top, &self.theme);
        screen.draw(frame, body, &self.theme);
        Footer::new(screen.hints()).draw(frame, bottom, &self.theme);
    }

    /// Forwards key presses, ignoring the release events that Windows also reports.
    fn on_event(&mut self, event: Event) {
        let Some(key): Option<KeyEvent> = event.as_key_press_event() else {
            return;
        };
        let action: Action = self.on_key(key);
        self.apply(action);
    }

    /// Handles global keys and delegates the rest to the active screen.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return Action::Quit;
        }
        match self.screens.last_mut() {
            Some(screen) => screen.on_key(key),
            None => Action::None,
        }
    }

    /// Applies an action to the stack of screens.
    fn apply(&mut self, action: Action) {
        match action {
            Action::None => {}
            Action::Open(screen) => self.screens.push(screen),
            Action::Back => {
                self.screens.pop();
            }
            Action::Quit => self.screens.clear(),
        }
    }
}
