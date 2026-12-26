//! Screen of a program that runs inside the interface.

use std::{
    io::{PipeReader, Read, Result},
    num::NonZeroU16,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    thread::{JoinHandle, spawn},
};

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
};
use vt100::{Cell, Color as CellColor, Parser, Screen};

use super::Component;
use crate::{sandbox::Size, tui::theme::Theme};

/// Lines kept after they leave the screen.
const HISTORY: usize = 5000;
/// Number of bytes read at once.
const CHUNK: usize = 8192;

/// Terminal emulator. The program only changes this copy and never the user's terminal.
pub struct Emulator {
    /// State of the screen, shared with the thread that reads the output.
    parser: Arc<Mutex<Parser>>,
    /// Thread that reads the output until its end.
    reader: Option<JoinHandle<Result<()>>>,
}

impl Emulator {
    /// Starts showing an output.
    pub fn new(size: Size, mut output: PipeReader) -> Self {
        let (rows, columns): (NonZeroU16, NonZeroU16) = Self::dimensions(size);
        let parser: Arc<Mutex<Parser>> = Arc::new(Mutex::new(Parser::new(rows, columns, HISTORY)));
        let shared: Arc<Mutex<Parser>> = Arc::clone(&parser);
        let reader: JoinHandle<Result<()>> = spawn(move || {
            let mut buffer: Vec<u8> = vec![0; CHUNK];
            loop {
                let count: usize = output.read(&mut buffer)?;
                if count == 0 {
                    return Ok(());
                }
                Self::lock(&shared).process(&buffer[..count]);
            }
        });
        Self {
            parser,
            reader: Some(reader),
        }
    }

    /// Changes the size of the screen.
    pub fn resize(&self, size: Size) {
        let (rows, columns): (NonZeroU16, NonZeroU16) = Self::dimensions(size);
        Self::lock(&self.parser)
            .screen_mut()
            .set_size(rows, columns);
    }

    /// Moves through the lines that left the screen. Positive numbers go back.
    pub fn scroll(&self, lines: isize) {
        let mut parser: MutexGuard<Parser> = Self::lock(&self.parser);
        let position: usize = parser.screen().scrollback().saturating_add_signed(lines);
        parser.screen_mut().set_scrollback(position);
    }

    /// Returns to the last line.
    pub fn follow(&self) {
        Self::lock(&self.parser).screen_mut().set_scrollback(0);
    }

    /// Waits until the rest of the output is on the screen. The program must have ended.
    pub fn finish(&mut self) {
        let Some(reader): Option<JoinHandle<Result<()>>> = self.reader.take() else {
            return;
        };
        let _: Option<Result<()>> = reader.join().ok();
    }

    /// Locks the screen. A failure of the reading thread does not prevent showing it.
    fn lock(parser: &Mutex<Parser>) -> MutexGuard<'_, Parser> {
        parser.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Converts a size to rows and columns, which cannot be zero.
    fn dimensions(size: Size) -> (NonZeroU16, NonZeroU16) {
        (
            NonZeroU16::new(size.rows).unwrap_or(NonZeroU16::MIN),
            NonZeroU16::new(size.columns).unwrap_or(NonZeroU16::MIN),
        )
    }

    /// Converts a color.
    fn color(color: CellColor) -> Color {
        match color {
            CellColor::Default => Color::Reset,
            CellColor::Idx(index) => Color::Indexed(index),
            CellColor::Rgb(red, green, blue) => Color::Rgb(red, green, blue),
        }
    }

    /// Converts the colors and attributes of a cell.
    fn style(cell: &Cell) -> Style {
        let attributes: [(bool, Modifier); 5] = [
            (cell.bold(), Modifier::BOLD),
            (cell.dim(), Modifier::DIM),
            (cell.italic(), Modifier::ITALIC),
            (cell.underline(), Modifier::UNDERLINED),
            (cell.inverse(), Modifier::REVERSED),
        ];
        let modifiers: Modifier = attributes
            .into_iter()
            .filter(|(enabled, _): &(bool, Modifier)| *enabled)
            .map(|(_, modifier): (bool, Modifier)| modifier)
            .collect();
        Style::new()
            .fg(Self::color(cell.fgcolor()))
            .bg(Self::color(cell.bgcolor()))
            .add_modifier(modifiers)
    }
}

impl Component for Emulator {
    /// Copies the screen cell by cell and places the cursor.
    fn draw(&self, frame: &mut Frame, area: Rect, _theme: &Theme) {
        let parser: MutexGuard<Parser> = Self::lock(&self.parser);
        let screen: &Screen = parser.screen();
        let buffer: &mut Buffer = frame.buffer_mut();
        for row in 0..area.height {
            for column in 0..area.width {
                let Some(cell): Option<&Cell> = screen.cell(row, column) else {
                    continue;
                };
                if cell.is_wide_continuation() {
                    continue;
                }
                let symbol: &str = if cell.has_contents() {
                    cell.contents()
                } else {
                    " "
                };
                buffer[(area.x + column, area.y + row)]
                    .set_symbol(symbol)
                    .set_style(Self::style(cell));
            }
        }

        let (row, column): (u16, u16) = screen.cursor_position();
        let visible: bool = !screen.hide_cursor() && screen.scrollback() == 0;
        if self.reader.is_some() && visible && row < area.height && column < area.width {
            frame.set_cursor_position((area.x + column, area.y + row));
        }
    }
}
