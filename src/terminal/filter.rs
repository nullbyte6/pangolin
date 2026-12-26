//! Removal of terminal commands that reach outside the screen or break the keyboard.

use std::mem::take;

/// Escape character.
const ESCAPE: u8 = 0x1B;
/// Bell character, which can end a system command.
const BELL: u8 = 0x07;
/// Characters that cancel a sequence.
const CANCEL: [u8; 2] = [0x18, 0x1A];
/// Longest system command that is kept.
const LIMIT: usize = 8192;
/// System commands allowed: titles, colors and links. The rest can, for example, write to
/// the clipboard or download files.
const ALLOWED: [&[u8]; 11] = [
    b"0", b"1", b"2", b"4", b"8", b"10", b"11", b"12", b"104", b"110", b"111",
];

/// Requests for the Windows keyboard protocol. Terminals that do not support it would break
/// the special keys into separate characters, so the standard sequences are used instead.
const KEYBOARD: [&[u8]; 2] = [b"?9001h", b"?9001l"];

/// Position inside an escape sequence.
#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    /// Regular text.
    Text,
    /// After an escape character.
    Escape,
    /// Inside a control sequence, such as a color or a cursor movement.
    Control,
    /// Inside a system command, which is kept until its end to decide.
    Command,
    /// Inside another kind of string, which is always removed.
    Ignored,
}

/// Filter for the output of a command. It remembers sequences split between two reads.
pub struct Filter {
    /// Current position.
    state: State,
    /// Whether the last character of a string was an escape, which may be its end.
    ending: bool,
    /// Control sequence or system command read so far, without its start.
    command: Vec<u8>,
}

impl Filter {
    /// Creates a filter that starts in regular text.
    pub fn new() -> Self {
        Self {
            state: State::Text,
            ending: false,
            command: Vec::new(),
        }
    }

    /// Returns the part of the input that is safe to show.
    pub fn apply(&mut self, input: &[u8]) -> Vec<u8> {
        let mut output: Vec<u8> = Vec::with_capacity(input.len());
        for &byte in input {
            match self.state {
                State::Text => self.text(byte, &mut output),
                State::Escape => self.escape(byte, &mut output),
                State::Control => self.control(byte, &mut output),
                State::Command | State::Ignored => self.string(byte, &mut output),
            }
        }
        output
    }

    /// Copies regular text and holds back escape characters.
    fn text(&mut self, byte: u8, output: &mut Vec<u8>) {
        if byte == ESCAPE {
            self.state = State::Escape;
        } else {
            output.push(byte);
        }
    }

    /// Decides what kind of sequence starts.
    fn escape(&mut self, byte: u8, output: &mut Vec<u8>) {
        self.state = match byte {
            ESCAPE => State::Escape,
            b'[' => State::Control,
            b']' => State::Command,
            b'P' | b'X' | b'^' | b'_' => State::Ignored,
            _ => {
                output.extend([ESCAPE, byte]);
                State::Text
            }
        };
    }

    /// Follows a control sequence until its final letter and copies it if it is allowed.
    fn control(&mut self, byte: u8, output: &mut Vec<u8>) {
        if byte == ESCAPE || CANCEL.contains(&byte) || self.command.len() > LIMIT {
            self.command.clear();
            self.state = State::Text;
            return self.text(byte, output);
        }
        self.command.push(byte);
        if !(b'@'..=b'~').contains(&byte) {
            return;
        }
        let command: Vec<u8> = take(&mut self.command);
        if !KEYBOARD.contains(&command.as_slice()) {
            output.extend(b"\x1b[");
            output.extend(&command);
        }
        self.state = State::Text;
    }

    /// Follows a string until it ends or is canceled.
    fn string(&mut self, byte: u8, output: &mut Vec<u8>) {
        if self.ending {
            self.ending = false;
            if byte == b'\\' {
                self.finish(output);
            } else {
                self.command.clear();
                self.escape(byte, output);
            }
        } else if byte == ESCAPE {
            self.ending = true;
        } else if CANCEL.contains(&byte) {
            self.command.clear();
            self.state = State::Text;
        } else if self.state == State::Command {
            if byte == BELL {
                self.finish(output);
            } else {
                self.command.push(byte);
                if self.command.len() > LIMIT {
                    self.command.clear();
                    self.state = State::Ignored;
                }
            }
        }
    }

    /// Ends a string and copies it only if it is an allowed system command.
    fn finish(&mut self, output: &mut Vec<u8>) {
        let command: Vec<u8> = take(&mut self.command);
        let number: &[u8] = command
            .split(|byte: &u8| *byte == b';')
            .next()
            .unwrap_or_default();
        if self.state == State::Command && ALLOWED.contains(&number) {
            output.extend(b"\x1b]");
            output.extend(&command);
            output.extend(b"\x1b\\");
        }
        self.state = State::Text;
    }
}
