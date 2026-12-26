//! Command running inside an AppContainer.

use std::{
    io::{Error, PipeReader, Result},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
};

use windows::Win32::{
    Foundation::{HANDLE, STATUS_CONTROL_C_EXIT, WAIT_EVENT, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{GetExitCodeProcess, PROCESS_INFORMATION, WaitForSingleObject},
};

use super::{interrupt::Interrupt, job::Job, profile::Profile, workspace::Workspace};
use crate::sandbox::Process;

/// Milliseconds between checks for an interruption.
const INTERVAL: u32 = 100;

/// Owns everything a running command needs. Fields are released in order: first the
/// processes die, then the workspace is closed and finally the profile is deleted.
pub struct AppContainerProcess {
    /// Main process of the command.
    handle: OwnedHandle,
    /// Combined output, until somebody takes it.
    output: Option<PipeReader>,
    /// Limits of the command.
    job: Job,
    /// Folder shared with the command, if any.
    workspace: Option<Workspace>,
    /// Identity and private folder of the command.
    _profile: Profile,
    /// Keeps pangolin alive on interruptions until everything above is released.
    interrupt: Interrupt,
}

impl AppContainerProcess {
    /// Takes ownership of a process that was just created.
    pub fn new(
        info: PROCESS_INFORMATION,
        output: PipeReader,
        job: Job,
        workspace: Option<Workspace>,
        profile: Profile,
        interrupt: Interrupt,
    ) -> Self {
        let _thread: OwnedHandle = unsafe { OwnedHandle::from_raw_handle(info.hThread.0) };
        Self {
            handle: unsafe { OwnedHandle::from_raw_handle(info.hProcess.0) },
            output: Some(output),
            job,
            workspace,
            _profile: profile,
            interrupt,
        }
    }
}

impl Process for AppContainerProcess {
    /// Hands over the reading end of the output pipe.
    fn take_output(&mut self) -> Option<PipeReader> {
        self.output.take()
    }

    /// Waits for the main process, kills the rest of the job and closes the workspace.
    ///
    /// An interruption kills the command and returns the code Windows uses for Ctrl+C.
    fn wait(&mut self) -> Result<u32> {
        let handle: HANDLE = HANDLE(self.handle.as_raw_handle());
        let mut code: u32 = 0;
        let mut state: WAIT_EVENT = WAIT_TIMEOUT;
        while state == WAIT_TIMEOUT && !self.interrupt.requested() {
            state = unsafe { WaitForSingleObject(handle, INTERVAL) };
        }
        match state {
            WAIT_OBJECT_0 => unsafe { GetExitCodeProcess(handle, &mut code)? },
            WAIT_TIMEOUT => code = STATUS_CONTROL_C_EXIT.0 as u32,
            _ => return Err(Error::last_os_error()),
        }
        self.job.terminate()?;
        self.workspace
            .as_mut()
            .map_or(Ok(()), |workspace: &mut Workspace| workspace.revoke())?;
        Ok(code)
    }
}
