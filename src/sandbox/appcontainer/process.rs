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

use super::{
    grant::Grant, home::Home, interrupt::Interrupt, job::Job, profile::Profile, stdio::Stdio,
};
use crate::sandbox::{Process, Size};

/// Owns everything a running command needs. Fields are released in order: first the
/// processes die, then the shared folders are closed, the home is
/// encrypted and finally the profile is deleted.
pub struct AppContainerProcess {
    /// Main process of the command.
    handle: OwnedHandle,
    /// Limits of the command.
    job: Job,
    /// Input and output of the command.
    stdio: Box<dyn Stdio>,
    /// Folders shared with the command.
    grants: Vec<Grant>,
    /// Persistent home of the command, if any.
    home: Option<Home>,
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
        home: Option<Home>,
        profile: Profile,
        interrupt: Interrupt,
    ) -> Self {
        let _thread: OwnedHandle = unsafe { OwnedHandle::from_raw_handle(info.hThread.0) };
        Self {
            handle: unsafe { OwnedHandle::from_raw_handle(info.hProcess.0) },
            job,
            stdio,
            grants,
            home,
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

    /// Kills the whole job.
    fn kill(&mut self) -> Result<()> {
        Ok(self.job.terminate()?)
    }

    /// Waits for the main process. When it ends, kills the rest of the job, closes the
    /// shared folders, encrypts the home and lets the output end. Every folder is tried
    /// even if one fails.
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
        let sealed: Result<()> = self
            .home
            .as_mut()
            .map_or(Ok(()), |home: &mut Home| home.close());
        result.and(sealed)?;
        self.stdio.close();
        Ok(Some(code))
    }
}
