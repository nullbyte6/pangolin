//! Application state and main loop.

use std::{io::Result, rc::Rc, time::Duration};

use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{Event, KeyCode, KeyEvent, KeyModifiers, poll, read},
    layout::{Constraint, Layout, Rect},
};

use crate::sandbox::Sandbox;

use super::{
    action::Action,
    component::{Component, Footer, Header},
    screen::{HomeScreen, Screen},
    theme::Theme,
};

/// Longest time between two draws while a program runs, so that it looks fluid.
const ACTIVE: Duration = Duration::from_millis(30);
/// Longest time between two draws otherwise, enough to follow the size of the window.
/// Keys are always handled at once.
const IDLE: Duration = Duration::from_millis(250);

/// Owns the open screens and dispatches events to the active one.
pub struct App {
    /// Open screens; the last one is active. The application ends when it is empty.
    screens: Vec<Box<dyn Screen>>,
    /// Styles used to draw everything.
    theme: Theme,
}

impl App {
    /// Creates the application with the home screen open.
    pub fn new(sandbox: Rc<dyn Sandbox>) -> Self {
        Self {
            screens: vec![Box::new(HomeScreen::new(sandbox))],
            theme: Theme::default(),
        }
    }

    /// Draws and handles events until no screen is left open.
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.screens.is_empty() {
            terminal.draw(|frame: &mut Frame| {
                self.update(frame.area());
                self.draw(frame);
            })?;
            if poll(self.interval())? {
                self.on_event(read()?);
            }
        }
        Ok(())
    }

    /// Returns how long to wait for a key before drawing again.
    fn interval(&self) -> Duration {
        match self.screens.last() {
            Some(screen) if screen.captures() => ACTIVE,
            _ => IDLE,
        }
    }

    /// Divides the window into header, body and footer.
    fn divide(area: Rect) -> [Rect; 3] {
        Layout::vertical([
            Constraint::Length(1),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area)
    }

    /// Lets the active screen follow what happens outside the keyboard.
    fn update(&mut self, area: Rect) {
        let [_, body, _]: [Rect; 3] = Self::divide(area);
        if let Some(screen) = self.screens.last_mut() {
            screen.update(body);
        }
    }

    /// Draws the header, the active screen and the footer.
    fn draw(&self, frame: &mut Frame) {
        let Some(screen): Option<&Box<dyn Screen>> = self.screens.last() else {
            return;
        };
        let [top, body, bottom]: [Rect; 3] = Self::divide(frame.area());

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

    /// Handles global keys, unless the active screen wants them, and delegates the rest.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        let Some(screen): Option<&mut Box<dyn Screen>> = self.screens.last_mut() else {
            return Action::None;
        };
        let quit: bool =
            key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
        if quit && !screen.captures() {
            return Action::Quit;
        }
        screen.on_key(key)
    }

    /// Applies an action to the stack of screens.
    fn apply(&mut self, action: Action) {
        match action {
            Action::None => {}
            Action::Open(screen) => self.screens.push(screen),
            Action::Replace(screen) => {
                self.screens.pop();
                self.screens.push(screen);
            }
            Action::Back => {
                self.screens.pop();
            }
            Action::Quit => self.screens.clear(),
        }
    }
}
