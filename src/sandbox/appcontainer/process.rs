//! Command running inside an AppContainer.

use std::{
    io::{Error, PipeReader, Result},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
};

use windows::Win32::{
    Foundation::{HANDLE, WAIT_OBJECT_0},
    System::Threading::{GetExitCodeProcess, INFINITE, PROCESS_INFORMATION, WaitForSingleObject},
};

use super::{job::Job, profile::Profile};
use crate::sandbox::Process;

/// Owns everything a running command needs. The job goes before the profile so that
/// the processes are killed before their folder is deleted.
pub struct AppContainerProcess {
    /// Main process of the command.
    handle: OwnedHandle,
    /// Combined output, until somebody takes it.
    output: Option<PipeReader>,
    /// Limits of the command.
    job: Job,
    /// Identity and private folder of the command.
    _profile: Profile,
}

impl AppContainerProcess {
    /// Takes ownership of a process that was just created.
    pub fn new(info: PROCESS_INFORMATION, output: PipeReader, job: Job, profile: Profile) -> Self {
        let _thread: OwnedHandle = unsafe { OwnedHandle::from_raw_handle(info.hThread.0) };
        Self {
            handle: unsafe { OwnedHandle::from_raw_handle(info.hProcess.0) },
            output: Some(output),
            job,
            _profile: profile,
        }
    }
}

impl Process for AppContainerProcess {
    /// Hands over the reading end of the output pipe.
    fn take_output(&mut self) -> Option<PipeReader> {
        self.output.take()
    }

    /// Waits for the main process and then kills the rest of the job.
    fn wait(&mut self) -> Result<u32> {
        let handle: HANDLE = HANDLE(self.handle.as_raw_handle());
        let mut code: u32 = 0;
        if unsafe { WaitForSingleObject(handle, INFINITE) } != WAIT_OBJECT_0 {
            return Err(Error::last_os_error());
        }
        unsafe { GetExitCodeProcess(handle, &mut code)? };
        self.job.terminate()?;
        Ok(code)
    }
}
