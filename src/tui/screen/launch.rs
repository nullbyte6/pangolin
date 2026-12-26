//! Form to choose a command and its permissions.

use std::{collections::BTreeMap, ffi::OsString, io::Result, path::PathBuf, rc::Rc};

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent},
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, BorderType, Padding},
};

use super::{PasswordScreen, ReviewScreen, Screen, SessionScreen};
use crate::{
    project::{FILE, Project, Variables},
    sandbox::{Command, Policy, Sandbox},
    tui::{
        action::Action,
        component::{Component, Hint, Input},
        theme::Theme,
    },
};

/// Position of the command among the fields.
const COMMAND: usize = 0;
/// Position of the workspace among the fields.
const WORKSPACE: usize = 1;
/// Position of the read-only folders among the fields.
const READ: usize = 2;
/// Position of the profile among the fields.
const PROFILE: usize = 3;
/// Position of the network, which goes after the fields.
const NETWORK: usize = 4;
/// Explanation of each position.
const HELP: [&str; 5] = [
    "Program and arguments. Use quotes for spaces.",
    "Folder that the program can read and modify. Empty to share nothing.",
    "Folders that the program can only read, separated by ';'.",
    "Name of an encrypted home that is kept between runs. Empty for a temporary one.",
    "Press space to allow or deny internet connections.",
];

/// Form with the options of a new sandbox.
pub struct LaunchScreen {
    /// Sandbox where the command will run.
    sandbox: Rc<dyn Sandbox>,
    /// Text fields.
    fields: [Input; NETWORK],
    /// Whether the network is allowed.
    network: bool,
    /// Position that receives the keyboard.
    focus: usize,
    /// Whether the form started with the permissions of the project.
    configured: bool,
    /// Environment variables of the project, which the form shows but cannot change.
    env: Variables,
    /// Problem with the last attempt.
    error: Option<String>,
}

impl LaunchScreen {
    /// Returns the form with the permissions of the project, or the question to approve them.
    ///
    /// If they cannot be read, the form is empty and shows the problem.
    pub fn open(sandbox: Rc<dyn Sandbox>) -> Box<dyn Screen> {
        match Self::load() {
            Ok(None) => Box::new(Self::new(sandbox)),
            Ok(Some((project, true))) => Box::new(Self::configured(sandbox, &project)),
            Ok(Some((project, false))) => Box::new(ReviewScreen::new(sandbox, project)),
            Err(error) => {
                let mut screen: Self = Self::new(sandbox);
                screen.error = Some(error.to_string());
                Box::new(screen)
            }
        }
    }

    /// Reads the configuration of the project and whether it is approved.
    fn load() -> Result<Option<(Project, bool)>> {
        let Some(project): Option<Project> = Project::find()? else {
            return Ok(None);
        };
        let approved: bool = project.is_approved()?;
        Ok(Some((project, approved)))
    }

    /// Creates a form with the permissions of an approved project.
    pub fn configured(sandbox: Rc<dyn Sandbox>, project: &Project) -> Self {
        let mut screen: Self = Self::new(sandbox);
        let read: Vec<String> = project
            .read
            .iter()
            .map(|path: &PathBuf| path.display().to_string())
            .collect();
        if let Some(workspace) = &project.workspace {
            screen.fields[WORKSPACE].set(&workspace.display().to_string());
        }
        screen.fields[READ].set(&read.join("; "));
        screen.fields[PROFILE].set(project.profile.as_deref().unwrap_or_default());
        screen.network = project.network;
        screen.configured = true;
        screen.env = project.env.clone();
        screen
    }

    /// Creates an empty form.
    pub fn new(sandbox: Rc<dyn Sandbox>) -> Self {
        let mut screen: Self = Self {
            sandbox,
            fields: [
                Input::new("Command"),
                Input::new("Workspace"),
                Input::new("Read-only folders"),
                Input::new("Profile"),
            ],
            network: false,
            focus: COMMAND,
            configured: false,
            env: Variables::default(),
            error: None,
        };
        screen.advance(0);
        screen
    }

    /// Moves the keyboard to another position, going around the ends.
    fn advance(&mut self, steps: usize) {
        self.focus = (self.focus + steps) % HELP.len();
        for (index, field) in self.fields.iter_mut().enumerate() {
            field.focus(index == self.focus);
        }
    }

    /// Returns the content of a field without spaces or quotes around it.
    fn text(&self, field: usize) -> &str {
        self.fields[field].value().trim().trim_matches('"')
    }

    /// Checks the form and opens the next screen.
    fn submit(&mut self) -> Action {
        let line: &str = self.fields[COMMAND].value().trim();
        let Some(command): Option<Command> = Command::parse(line) else {
            self.error = Some("Write a command to run".to_owned());
            return Action::None;
        };
        let variables: BTreeMap<String, OsString> = match self.env.expand() {
            Ok(variables) => variables,
            Err(error) => {
                self.error = Some(error.to_string());
                return Action::None;
            }
        };
        let policy: Policy = Policy {
            variables,
            network: self.network,
            workspace: Some(self.text(WORKSPACE))
                .filter(|path: &&str| !path.is_empty())
                .map(PathBuf::from),
            read: self.fields[READ]
                .value()
                .split(';')
                .map(|path: &str| path.trim().trim_matches('"'))
                .filter(|path: &&str| !path.is_empty())
                .map(PathBuf::from)
                .collect(),
            ..Policy::default()
        };
        let profile: String = self.text(PROFILE).to_owned();
        let session: SessionScreen =
            SessionScreen::new(Rc::clone(&self.sandbox), command, policy, &profile);
        if profile.is_empty() {
            self.error = None;
            return Action::Open(Box::new(session));
        }
        match self.sandbox.has_profile(&profile) {
            Ok(exists) => {
                self.error = None;
                Action::Open(Box::new(PasswordScreen::new(profile, exists, session)))
            }
            Err(error) => {
                self.error = Some(error.to_string());
                Action::None
            }
        }
    }
}

impl Component for LaunchScreen {
    /// Draws the fields, the network switch and the help or the error.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let mut block: Block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(theme.border)
            .padding(Padding::uniform(1));
        if self.configured {
            block = block.title(Line::styled(format!(" {FILE} "), theme.accent));
        }
        let extra: u16 = u16::from(!self.env.is_empty());
        let [
            command,
            workspace,
            read,
            profile,
            network,
            variables,
            _,
            message,
        ]: [Rect; 8] = Layout::vertical([1, 1, 1, 1, 1, extra, 1, 1].map(Constraint::Length))
            .areas(block.inner(area));
        frame.render_widget(block, area);
        for (field, row) in self.fields.iter().zip([command, workspace, read, profile]) {
            field.draw(frame, row, theme);
        }

        let (label, state): (Style, &str) = (
            if self.focus == NETWORK {
                theme.accent
            } else {
                theme.muted
            },
            if self.network {
                "[x] allowed"
            } else {
                "[ ] denied"
            },
        );
        let switch: Line = Line::from(vec![
            Span::styled(format!("{:<18}", "Network"), label),
            Span::styled(state, theme.text),
        ]);
        frame.render_widget(switch, network);
        let names: Line = Line::from(vec![
            Span::styled(format!("{:<18}", "Variables"), theme.muted),
            Span::styled(self.env.names(), theme.text),
        ]);
        frame.render_widget(names, variables);
        let text: Line = self.error.as_ref().map_or_else(
            || Line::styled(HELP[self.focus], theme.muted),
            |error: &String| Line::styled(error.as_str(), theme.danger),
        );
        frame.render_widget(text, message);
    }
}

impl Screen for LaunchScreen {
    /// Returns the screen title.
    fn title(&self) -> &str {
        "new sandbox"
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
                label: "run",
            },
            Hint {
                key: "esc",
                label: "back",
            },
        ]
    }

    /// Moves between positions, runs the command or edits the current field.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        match key.code {
            KeyCode::Esc => return Action::Back,
            KeyCode::Enter => return self.submit(),
            KeyCode::Tab | KeyCode::Down => self.advance(1),
            KeyCode::BackTab | KeyCode::Up => self.advance(HELP.len() - 1),
            KeyCode::Char(' ') if self.focus == NETWORK => self.network = !self.network,
            _ => {
                self.error = None;
                if let Some(field) = self.fields.get_mut(self.focus) {
                    field.on_key(key);
                }
            }
        }
        Action::None
    }
}
