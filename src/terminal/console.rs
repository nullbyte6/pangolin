//! Windows console in raw mode.

use std::{
    io::{Read, Result, Write, stdin, stdout},
    os::windows::io::AsRawHandle,
};

use ratatui::crossterm::terminal::size;
use windows::{
    Win32::{
        Foundation::HANDLE,
        System::Console::{
            CONSOLE_MODE, DISABLE_NEWLINE_AUTO_RETURN, ENABLE_EXTENDED_FLAGS,
            ENABLE_PROCESSED_OUTPUT, ENABLE_VIRTUAL_TERMINAL_INPUT,
            ENABLE_VIRTUAL_TERMINAL_PROCESSING, ENABLE_WRAP_AT_EOL_OUTPUT, GetConsoleMode,
            ReadConsoleW, SetConsoleMode,
        },
    },
    core::Result as WindowsResult,
};

use super::Terminal;
use crate::sandbox::Size;

/// Undoes what a command may leave behind if it is killed: alternate screen, mouse and focus
/// reports, bracketed paste, special keyboard, hidden cursor and colors.
const RESET: &[u8] = b"\x1b[?1049l\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1006l\x1b[?1004l\
\x1b[?2004l\x1b[?9001l\x1b[?1l\x1b[?25h\x1b[0m";
/// Number of UTF-16 units read at once.
const CHUNK: usize = 1024;

/// Console of the user, with the modes it had before.
pub struct ConsoleTerminal {
    /// Original input mode.
    input: CONSOLE_MODE,
    /// Original output mode.
    output: CONSOLE_MODE,
}

impl ConsoleTerminal {
    /// Switches the console to raw mode, or returns `None` if there is no console.
    ///
    /// Without processed input, Ctrl+C reaches the command as a key. Ctrl+Break still
    /// interrupts pangolin, so there is always a way out.
    pub fn open() -> Result<Option<Self>> {
        let mut input: CONSOLE_MODE = CONSOLE_MODE::default();
        let mut output: CONSOLE_MODE = CONSOLE_MODE::default();
        let found: WindowsResult<()> = unsafe {
            GetConsoleMode(Self::stdin(), &mut input)
                .and_then(|()| GetConsoleMode(Self::stdout(), &mut output))
        };
        if found.is_err() {
            return Ok(None);
        }
        let terminal: Self = Self { input, output };
        unsafe {
            SetConsoleMode(
                Self::stdin(),
                ENABLE_VIRTUAL_TERMINAL_INPUT | ENABLE_EXTENDED_FLAGS,
            )?;
            SetConsoleMode(
                Self::stdout(),
                ENABLE_PROCESSED_OUTPUT
                    | ENABLE_WRAP_AT_EOL_OUTPUT
                    | ENABLE_VIRTUAL_TERMINAL_PROCESSING
                    | DISABLE_NEWLINE_AUTO_RETURN,
            )?;
        }
        Ok(Some(terminal))
    }

    /// Returns the standard input handle.
    fn stdin() -> HANDLE {
        HANDLE(stdin().as_raw_handle())
    }

    /// Returns the standard output handle.
    fn stdout() -> HANDLE {
        HANDLE(stdout().as_raw_handle())
    }
}

impl Terminal for ConsoleTerminal {
    /// Returns the size of the visible window.
    fn size(&self) -> Result<Size> {
        let (columns, rows): (u16, u16) = size()?;
        Ok(Size { columns, rows })
    }

    /// Returns a reader over the console input.
    fn keyboard(&self) -> Box<dyn Read + Send> {
        Box::new(Keyboard::default())
    }
}

impl Drop for ConsoleTerminal {
    /// Cleans up the screen state and restores the original modes.
    fn drop(&mut self) {
        let _: Result<()> = stdout().write_all(RESET).and_then(|()| stdout().flush());
        let _: WindowsResult<()> = unsafe { SetConsoleMode(Self::stdin(), self.input) };
        let _: WindowsResult<()> = unsafe { SetConsoleMode(Self::stdout(), self.output) };
    }
}

/// Reader that converts the console input to UTF-8.
///
/// The standard library reader is not used because it swallows Ctrl+Z.
#[derive(Default)]
struct Keyboard {
    /// Converted text that did not fit in the last read.
    pending: Vec<u8>,
    /// First half of a character whose second half has not arrived yet.
    half: Option<u16>,
}

impl Read for Keyboard {
    /// Waits for keys and copies as many bytes as fit.
    fn read(&mut self, buffer: &mut [u8]) -> Result<usize> {
        while self.pending.is_empty() {
            let mut units: [u16; CHUNK] = [0; CHUNK];
            let mut count: u32 = 0;
            unsafe {
                ReadConsoleW(
                    ConsoleTerminal::stdin(),
                    units.as_mut_ptr().cast(),
                    CHUNK as u32,
                    &mut count,
                    None,
                )?
            };
            let mut text: Vec<u16> = self.half.take().into_iter().collect();
            text.extend_from_slice(&units[..count as usize]);
            self.half = text.pop_if(|unit: &mut u16| (0xD800..0xDC00).contains(unit));
            self.pending = String::from_utf16_lossy(&text).into_bytes();
        }
        let count: usize = buffer.len().min(self.pending.len());
        buffer[..count].copy_from_slice(&self.pending[..count]);
        self.pending.drain(..count);
        Ok(count)
    }
}
