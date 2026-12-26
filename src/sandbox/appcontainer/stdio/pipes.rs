//! Plain connection for commands that are not used from a terminal.

use std::{
    fs::File,
    io::{PipeReader, PipeWriter, Result, pipe},
    os::windows::io::AsRawHandle,
};

use windows::Win32::{
    Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation},
    System::Threading::{
        CREATE_NO_WINDOW, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, PROCESS_CREATION_FLAGS,
        STARTF_USESTDHANDLES, STARTUPINFOW,
    },
};

use super::Stdio;
use crate::sandbox::{Size, appcontainer::attributes::Attributes};

/// Empty input and a single pipe for both outputs.
pub struct Pipes {
    /// Handles that the command inherits: input and output.
    handles: [HANDLE; 2],
    /// Empty input of the command.
    _input: File,
    /// Writing end of the output, until the command has its own copy.
    writer: Option<PipeWriter>,
    /// Reading end of the output, until somebody takes it.
    reader: Option<PipeReader>,
}

impl Pipes {
    /// Creates the pipe and opens the empty input.
    pub fn new() -> Result<Self> {
        let input: File = File::open("NUL")?;
        let (reader, writer): (PipeReader, PipeWriter) = pipe()?;
        Ok(Self {
            handles: [Self::inheritable(&input)?, Self::inheritable(&writer)?],
            _input: input,
            writer: Some(writer),
            reader: Some(reader),
        })
    }

    /// Lets the child inherit a handle. The handle list keeps every other handle private.
    fn inheritable(source: &impl AsRawHandle) -> Result<HANDLE> {
        let handle: HANDLE = HANDLE(source.as_raw_handle());
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT)? };
        Ok(handle)
    }
}

impl Stdio for Pipes {
    /// Limits inheritance to the two handles.
    fn attach<'a>(&'a self, attributes: &mut Attributes<'a>) -> Result<()> {
        attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &self.handles)?;
        Ok(())
    }

    /// Uses the pipes and gives the command no console at all.
    fn configure(&self, startup: &mut STARTUPINFOW) -> PROCESS_CREATION_FLAGS {
        startup.dwFlags = STARTF_USESTDHANDLES;
        startup.hStdInput = self.handles[0];
        startup.hStdOutput = self.handles[1];
        startup.hStdError = self.handles[1];
        CREATE_NO_WINDOW
    }

    /// Returns nothing, because the input is empty.
    fn take_input(&mut self) -> Option<PipeWriter> {
        None
    }

    /// Hands over the reading end of the pipe.
    fn take_output(&mut self) -> Option<PipeReader> {
        self.reader.take()
    }

    /// Does nothing, because a pipe has no size.
    fn resize(&self, _size: Size) -> Result<()> {
        Ok(())
    }

    /// Closes the writing end. The command keeps its own copy while it lives.
    fn close(&mut self) {
        self.writer = None;
    }
}
