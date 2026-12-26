//! Private console for interactive commands, based on ConPTY.

use std::{
    io::{PipeReader, PipeWriter, Result, pipe},
    os::windows::io::AsRawHandle,
};

use windows::Win32::{
    Foundation::HANDLE,
    System::{
        Console::{
            COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON, PSEUDOCONSOLE_INHERIT_CURSOR,
            ResizePseudoConsole,
        },
        Threading::{
            PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_CREATION_FLAGS, STARTF_USESTDHANDLES,
            STARTUPINFOW,
        },
    },
};

use super::Stdio;
use crate::sandbox::{Size, appcontainer::attributes::Attributes};

/// Console that only the command can see. Its content travels as text and escape sequences.
pub struct PseudoConsole {
    /// System handle, until it is closed.
    handle: Option<HPCON>,
    /// Writing end of the input, until somebody takes it.
    input: Option<PipeWriter>,
    /// Reading end of the output, until somebody takes it.
    output: Option<PipeReader>,
}

impl PseudoConsole {
    /// Creates a console that continues at the current cursor position.
    ///
    /// The console first asks for that position through its output, and expects the answer
    /// of the terminal in its input. It keeps its own copies of the other two pipe ends.
    pub fn new(size: Size) -> Result<Self> {
        let (reader, input): (PipeReader, PipeWriter) = pipe()?;
        let (output, writer): (PipeReader, PipeWriter) = pipe()?;
        let handle: HPCON = unsafe {
            CreatePseudoConsole(
                Self::coordinates(size),
                HANDLE(reader.as_raw_handle()),
                HANDLE(writer.as_raw_handle()),
                PSEUDOCONSOLE_INHERIT_CURSOR,
            )?
        };
        Ok(Self {
            handle: Some(handle),
            input: Some(input),
            output: Some(output),
        })
    }

    /// Converts a size to the signed type of the system.
    fn coordinates(size: Size) -> COORD {
        COORD {
            X: size.columns.min(i16::MAX as u16) as i16,
            Y: size.rows.min(i16::MAX as u16) as i16,
        }
    }
}

impl Stdio for PseudoConsole {
    /// Connects the process to the console.
    fn attach<'a>(&'a self, attributes: &mut Attributes<'a>) -> Result<()> {
        let handle: HPCON = self.handle.unwrap_or_default();
        attributes.set_handle(PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, handle.0)?;
        Ok(())
    }

    /// Leaves the handles empty so that the command uses its console instead of ours.
    fn configure(&self, startup: &mut STARTUPINFOW) -> PROCESS_CREATION_FLAGS {
        startup.dwFlags = STARTF_USESTDHANDLES;
        PROCESS_CREATION_FLAGS::default()
    }

    /// Hands over the keyboard of the console.
    fn take_input(&mut self) -> Option<PipeWriter> {
        self.input.take()
    }

    /// Hands over the screen of the console.
    fn take_output(&mut self) -> Option<PipeReader> {
        self.output.take()
    }

    /// Changes the size of the console.
    fn resize(&self, size: Size) -> Result<()> {
        let Some(handle): Option<HPCON> = self.handle else {
            return Ok(());
        };
        unsafe { ResizePseudoConsole(handle, Self::coordinates(size))? };
        Ok(())
    }

    /// Closes the console, which first writes out what is left on its screen.
    ///
    /// That blocks until somebody reads it, so an output that nobody took is dropped before.
    fn close(&mut self) {
        self.input = None;
        self.output = None;
        let Some(handle): Option<HPCON> = self.handle.take() else {
            return;
        };
        unsafe { ClosePseudoConsole(handle) };
    }
}

impl Drop for PseudoConsole {
    /// Closes the console if nobody did it before.
    fn drop(&mut self) {
        self.close();
    }
}
