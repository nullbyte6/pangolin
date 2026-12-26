//! Program running inside the sandbox and inside the interface.

use std::{
    io::{Error, PipeReader, PipeWriter, Result, Write},
    mem::{replace, take},
    path::{Path, PathBuf, absolute},
    rc::Rc,
    time::Duration,
};

use ratatui::{
    Frame,
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    layout::Rect,
    style::Style,
    text::Line,
    widgets::{Block, BorderType, Paragraph, Wrap},
};

use super::Screen;
use crate::{
    sandbox::{Account, Command, Policy, Process, Sandbox, Size},
    tui::{
        action::Action,
        component::{Component, Emulator, Hint},
        keys::encode,
        theme::Theme,
    },
};

/// Answer to the first question of the private console, which asks where the cursor is.
const ORIGIN: &[u8] = b"\x1b[1;1R";
/// Lines moved by each scroll key.
const SCROLL: isize = 10;

/// Moment in the life of a session.
enum State {
    /// Nothing has started. The flag tells whether the user has already seen the notice.
    Waiting(bool),
    /// The program is running.
    Running {
        /// Program inside the sandbox.
        process: Box<dyn Process>,
        /// Keyboard of the program.
        input: PipeWriter,
        /// Screen of the program.
        emulator: Emulator,
    },
    /// The program ended.
    Finished {
        /// Last screen of the program.
        emulator: Emulator,
        /// Exit code.
        code: u32,
    },
    /// The program could not start or its cleanup failed.
    Failed(String),
}

/// Shows a program, sends it the keyboard and keeps its permissions in sight.
pub struct SessionScreen {
    /// Sandbox where the program runs.
    sandbox: Rc<dyn Sandbox>,
    /// Program to run.
    command: Command,
    /// Permissions, until the program starts.
    policy: Policy,
    /// Permissions in words.
    summary: String,
    /// Current moment.
    state: State,
    /// Size of the screen of the program.
    size: Size,
}

impl SessionScreen {
    /// Prepares a session. The program starts after the first draw.
    pub fn new(sandbox: Rc<dyn Sandbox>, command: Command, policy: Policy, profile: &str) -> Self {
        let summary: String = Self::summarize(&policy, profile);
        Self {
            sandbox,
            command,
            policy,
            summary,
            state: State::Waiting(false),
            size: Size {
                columns: 0,
                rows: 0,
            },
        }
    }

    /// Adds the profile that the program will use.
    pub fn log_in(&mut self, account: Account) {
        self.policy.profile = Some(account);
    }

    /// Returns the last folder of a path, or the whole path if it has none.
    fn folder(path: &Path) -> String {
        let full: PathBuf = absolute(path).unwrap_or_else(|_: Error| path.to_owned());
        full.file_name()
            .unwrap_or(full.as_os_str())
            .to_string_lossy()
            .into_owned()
    }

    /// Describes the permissions.
    fn summarize(policy: &Policy, profile: &str) -> String {
        let network: &str = if policy.network { "allowed" } else { "denied" };
        let workspace: String = policy
            .workspace
            .as_deref()
            .map_or("none".to_owned(), Self::folder);
        let profile: &str = if profile.is_empty() {
            "temporary"
        } else {
            profile
        };
        let folders: usize = policy.read.len();
        format!(
            " network {network} · profile {profile} · read-only folders {folders} · workspace {workspace} "
        )
    }

    /// Starts the program and forgets the password.
    fn start(&mut self) -> Result<State> {
        let policy: Policy = take(&mut self.policy);
        let mut process: Box<dyn Process> =
            self.sandbox
                .spawn(&self.command, &policy, Some(self.size))?;
        let output: PipeReader = process.take_output().ok_or_else(Self::disconnected)?;
        let emulator: Emulator = Emulator::new(self.size, output);
        let mut input: PipeWriter = process.take_input().ok_or_else(Self::disconnected)?;
        input.write_all(ORIGIN)?;
        Ok(State::Running {
            process,
            input,
            emulator,
        })
    }

    /// Builds the error for a program without input or output.
    fn disconnected() -> Error {
        Error::other("the program has no terminal")
    }

    /// Moves to the next state, if there is one.
    fn follow(&mut self) -> Result<()> {
        match &mut self.state {
            State::Waiting(seen) if !*seen => *seen = true,
            State::Waiting(_) => self.state = self.start()?,
            State::Running { process, .. } => {
                let code: Option<u32> = process.poll(Duration::ZERO)?;
                let Some(code): Option<u32> = code else {
                    return Ok(());
                };
                let last: State = replace(&mut self.state, State::Waiting(true));
                if let State::Running { mut emulator, .. } = last {
                    emulator.finish();
                    self.state = State::Finished { emulator, code };
                }
            }
            State::Finished { .. } | State::Failed(_) => {}
        }
        Ok(())
    }

    /// Adapts the program to a new size.
    fn resize(&mut self, size: Size) -> Result<()> {
        if self.size == size {
            return Ok(());
        }
        self.size = size;
        match &mut self.state {
            State::Running {
                process, emulator, ..
            } => {
                emulator.resize(size);
                process.resize(size)
            }
            State::Finished { emulator, .. } => {
                emulator.resize(size);
                Ok(())
            }
            State::Waiting(_) | State::Failed(_) => Ok(()),
        }
    }

    /// Handles the keys of the interface and sends the rest to the program.
    fn send(&mut self, key: KeyEvent) -> Result<()> {
        let State::Running {
            process,
            input,
            emulator,
        } = &mut self.state
        else {
            return Ok(());
        };
        match key.code {
            KeyCode::Char('q') if key.modifiers == KeyModifiers::CONTROL => process.kill(),
            KeyCode::PageUp if key.modifiers == KeyModifiers::SHIFT => {
                emulator.scroll(SCROLL);
                Ok(())
            }
            KeyCode::PageDown if key.modifiers == KeyModifiers::SHIFT => {
                emulator.scroll(-SCROLL);
                Ok(())
            }
            _ => {
                emulator.follow();
                input.write_all(&encode(key))
            }
        }
    }

    /// Shows an error instead of the program.
    fn check(&mut self, result: Result<()>) {
        if let Err(error) = result {
            self.state = State::Failed(error.to_string());
        }
    }
}

impl Component for SessionScreen {
    /// Draws the program inside a frame with its permissions and its result.
    fn draw(&self, frame: &mut Frame, area: Rect, theme: &Theme) {
        let mut block: Block = Block::bordered()
            .title(Line::styled(self.summary.as_str(), theme.accent))
            .border_type(BorderType::Rounded)
            .border_style(theme.border);
        let body: Rect = block.inner(area);
        match &self.state {
            State::Waiting(_) => {
                frame.render_widget(Line::styled("Starting...", theme.muted), body);
            }
            State::Running { emulator, .. } => emulator.draw(frame, body, theme),
            State::Finished { emulator, code } => {
                let style: Style = if *code == 0 {
                    theme.accent
                } else {
                    theme.danger
                };
                let text: String = if *code > u32::from(u16::MAX) {
                    format!(" finished with code {code:#X} ")
                } else {
                    format!(" finished with code {code} ")
                };
                block = block.title_bottom(Line::styled(text, style));
                emulator.draw(frame, body, theme);
            }
            State::Failed(error) => {
                let text: Paragraph = Paragraph::new(error.as_str())
                    .style(theme.danger)
                    .wrap(Wrap { trim: true });
                frame.render_widget(text, body);
            }
        }
        frame.render_widget(block, area);
    }
}

impl Screen for SessionScreen {
    /// Returns the screen title.
    fn title(&self) -> &str {
        "sandbox"
    }

    /// Returns the keys that work at this moment.
    fn hints(&self) -> &[Hint] {
        match self.state {
            State::Waiting(_) => &[],
            State::Running { .. } => &[
                Hint {
                    key: "ctrl+q",
                    label: "kill",
                },
                Hint {
                    key: "shift+pgup/pgdn",
                    label: "scroll",
                },
            ],
            State::Finished { .. } => &[
                Hint {
                    key: "esc",
                    label: "back",
                },
                Hint {
                    key: "pgup/pgdn",
                    label: "scroll",
                },
            ],
            State::Failed(_) => &[Hint {
                key: "esc",
                label: "back",
            }],
        }
    }

    /// Keeps every key for the program while it runs.
    fn captures(&self) -> bool {
        matches!(self.state, State::Waiting(_) | State::Running { .. })
    }

    /// Follows the size of the window and the life of the program.
    fn update(&mut self, area: Rect) {
        let body: Rect = Block::bordered().inner(area);
        let size: Size = Size {
            columns: body.width.max(1),
            rows: body.height.max(1),
        };
        let result: Result<()> = self.resize(size).and_then(|()| self.follow());
        self.check(result);
    }

    /// Sends the key to the program, or moves around when it has ended.
    fn on_key(&mut self, key: KeyEvent) -> Action {
        if self.captures() {
            let result: Result<()> = self.send(key);
            self.check(result);
            return Action::None;
        }
        match (&self.state, key.code) {
            (_, KeyCode::Esc) => return Action::Back,
            (State::Finished { emulator, .. }, KeyCode::PageUp) => emulator.scroll(SCROLL),
            (State::Finished { emulator, .. }, KeyCode::PageDown) => emulator.scroll(-SCROLL),
            _ => {}
        }
        Action::None
    }
}
