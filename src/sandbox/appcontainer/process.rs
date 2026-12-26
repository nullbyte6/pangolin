//! Command running inside an AppContainer.

use std::{
    io::{Error, PipeReader, PipeWriter, Result},
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    time::Duration,
};

use windows::Win32::{
    Foundation::{HANDLE, STATUS_CONTROL_C_EXIT, WAIT_EVENT, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{GetExitCodeProcess, PROCESS_INFORMATION, WaitForSingleObject},
};

use super::{grant::Grant, interrupt::Interrupt, job::Job, profile::Profile, stdio::Stdio};
use crate::sandbox::{Process, Size};

/// Owns everything a running command needs. Fields are released in order: first the
/// processes die, then the shared folders are closed and finally the profile is deleted.
pub struct AppContainerProcess {
    /// Main process of the command.
    handle: OwnedHandle,
    /// Limits of the command.
    job: Job,
    /// Input and output of the command.
    stdio: Box<dyn Stdio>,
    /// Folders shared with the command.
    grants: Vec<Grant>,
    /// Identity and private folder of the command.
    _profile: Profile,
    /// Keeps pangolin alive on interruptions until everything above is released.
    interrupt: Interrupt,
}

impl AppContainerProcess {
    /// Takes ownership of a process that was just created.
    pub fn new(
        info: PROCESS_INFORMATION,
        stdio: Box<dyn Stdio>,
        job: Job,
        grants: Vec<Grant>,
        profile: Profile,
        interrupt: Interrupt,
    ) -> Self {
        let _thread: OwnedHandle = unsafe { OwnedHandle::from_raw_handle(info.hThread.0) };
        Self {
            handle: unsafe { OwnedHandle::from_raw_handle(info.hProcess.0) },
            job,
            stdio,
            grants,
            _profile: profile,
            interrupt,
        }
    }
}

impl Process for AppContainerProcess {
    /// Hands over the writing end of the input.
    fn take_input(&mut self) -> Option<PipeWriter> {
        self.stdio.take_input()
    }

    /// Hands over the reading end of the output.
    fn take_output(&mut self) -> Option<PipeReader> {
        self.stdio.take_output()
    }

    /// Changes the size of the console of the command.
    fn resize(&mut self, size: Size) -> Result<()> {
        self.stdio.resize(size)
    }

    /// Waits for the main process. When it ends, kills the rest of the job, closes the
    /// shared folders and lets the output end. Every folder is tried even if one fails.
    ///
    /// An interruption kills the command and returns the code Windows uses for Ctrl+C.
    fn poll(&mut self, timeout: Duration) -> Result<Option<u32>> {
        let handle: HANDLE = HANDLE(self.handle.as_raw_handle());
        let mut code: u32 = 0;
        let state: WAIT_EVENT = unsafe { WaitForSingleObject(handle, timeout.as_millis() as u32) };
        match state {
            WAIT_OBJECT_0 => unsafe { GetExitCodeProcess(handle, &mut code)? },
            WAIT_TIMEOUT if !self.interrupt.requested() => return Ok(None),
            WAIT_TIMEOUT => code = STATUS_CONTROL_C_EXIT.0 as u32,
            _ => return Err(Error::last_os_error()),
        }
        self.job.terminate()?;
        let mut result: Result<()> = Ok(());
        for grant in &mut self.grants {
            result = result.and(grant.revoke());
        }
        result?;
        self.stdio.close();
        Ok(Some(code))
    }
}
