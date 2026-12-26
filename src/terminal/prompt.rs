//! Questions for the user in the terminal.

use std::io::{Error, ErrorKind, Result, Stderr, Write, stderr};

use ratatui::crossterm::{
    event::{Event, KeyCode, KeyEvent, KeyModifiers, read},
    terminal::{disable_raw_mode, enable_raw_mode},
};

use crate::sandbox::Password;

/// Asks for a password in the terminal without showing what is typed.
pub fn ask(question: &str) -> Result<Password> {
    let mut output: Stderr = stderr();
    write!(output, "{question}: ")?;
    output.flush()?;
    enable_raw_mode().map_err(|error: Error| {
        Error::new(
            error.kind(),
            format!("a terminal is needed to ask for the password: {error}"),
        )
    })?;
    let result: Result<Password> = collect();
    disable_raw_mode()?;
    writeln!(output)?;
    result
}

/// Asks a yes or no question. Only the key `y` means yes.
pub fn confirm(question: &str) -> Result<bool> {
    let mut output: Stderr = stderr();
    write!(output, "{question} [y/N] ")?;
    output.flush()?;
    enable_raw_mode()?;
    let result: Result<bool> = choose();
    disable_raw_mode()?;
    writeln!(output)?;
    result
}

/// Waits for the first key.
fn choose() -> Result<bool> {
    loop {
        let event: Event = read()?;
        let Some(key): Option<KeyEvent> = event.as_key_press_event() else {
            continue;
        };
        if !matches!(key.code, KeyCode::Modifier(_)) {
            return Ok(matches!(key.code, KeyCode::Char('y' | 'Y')));
        }
    }
}

/// Reads keys until the user confirms or cancels.
fn collect() -> Result<Password> {
    let mut password: Password = Password::new(String::with_capacity(256));
    loop {
        let event: Event = read()?;
        let Some(key): Option<KeyEvent> = event.as_key_press_event() else {
            continue;
        };
        let control: bool = key.modifiers.contains(KeyModifiers::CONTROL)
            && !key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Enter => return Ok(password),
            KeyCode::Esc => return Err(canceled()),
            KeyCode::Char('c') if control => return Err(canceled()),
            KeyCode::Char(character) if !control => password.push(character),
            KeyCode::Backspace => {
                password.pop();
            }
            _ => {}
        }
    }
}

/// Builds the error for a question left without an answer.
fn canceled() -> Error {
    Error::new(ErrorKind::Interrupted, "canceled")
}
