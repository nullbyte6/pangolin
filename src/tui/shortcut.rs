//! Commands of the interface, shared by the home screen and the palette.

use std::rc::Rc;

use ratatui::crossterm::event::KeyCode;

use super::{
    action::Action,
    screen::{HelpScreen, LaunchScreen, PasswdScreen},
};
use crate::sandbox::Sandbox;

/// Every command, in the order of the palette.
pub const SHORTCUTS: [Shortcut; 4] = [
    Shortcut {
        code: KeyCode::Enter,
        key: "enter",
        name: "New sandbox",
        description: "Run a program with the permissions you choose",
        run: |sandbox: &Rc<dyn Sandbox>| {
            Action::Open(Box::new(LaunchScreen::new(Rc::clone(sandbox))))
        },
    },
    Shortcut {
        code: KeyCode::Char('p'),
        key: "p",
        name: "Change password",
        description: "Change the password of a profile",
        run: |sandbox: &Rc<dyn Sandbox>| {
            Action::Open(Box::new(PasswdScreen::new(Rc::clone(sandbox))))
        },
    },
    Shortcut {
        code: KeyCode::Char('?'),
        key: "?",
        name: "Help",
        description: "Learn what pangolin does",
        run: |_: &Rc<dyn Sandbox>| Action::Open(Box::new(HelpScreen)),
    },
    Shortcut {
        code: KeyCode::Char('q'),
        key: "q",
        name: "Quit",
        description: "Close pangolin",
        run: |_: &Rc<dyn Sandbox>| Action::Quit,
    },
];

/// Command that the user can start with a key or from the palette.
pub struct Shortcut {
    /// Key that starts it on the home screen.
    pub code: KeyCode,
    /// Name of the key.
    pub key: &'static str,
    /// Short name.
    pub name: &'static str,
    /// What it does.
    pub description: &'static str,
    /// Builds the action that starts it.
    pub run: fn(&Rc<dyn Sandbox>) -> Action,
}

impl Shortcut {
    /// Returns whether the name or the description contains a text in lowercase.
    pub fn matches(&self, text: &str) -> bool {
        self.name.to_lowercase().contains(text) || self.description.to_lowercase().contains(text)
    }
}
