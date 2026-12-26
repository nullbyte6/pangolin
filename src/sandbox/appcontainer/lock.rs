//! Mutual exclusion between all the pangolin processes of the user.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::{
    Win32::{
        Foundation::{HANDLE, WAIT_FAILED},
        System::Threading::{CreateMutexW, INFINITE, ReleaseMutex, WaitForSingleObject},
    },
    core::{Error, Result, w},
};

/// Held while permissions change. Changing them means reading and writing the whole list,
/// so two simultaneous changes to the same folder could undo each other.
pub struct Lock {
    /// System mutex, shared by name.
    handle: OwnedHandle,
}

impl Lock {
    /// Waits until no other process holds the lock. One that died holding it does not count.
    pub fn new() -> Result<Self> {
        let raw: HANDLE = unsafe { CreateMutexW(None, false, w!(r"Local\pangolin.permissions"))? };
        let handle: OwnedHandle = unsafe { OwnedHandle::from_raw_handle(raw.0) };
        if unsafe { WaitForSingleObject(raw, INFINITE) } == WAIT_FAILED {
            return Err(Error::from_thread());
        }
        Ok(Self { handle })
    }
}

impl Drop for Lock {
    /// Lets the next process continue.
    fn drop(&mut self) {
        let _: Result<()> = unsafe { ReleaseMutex(HANDLE(self.handle.as_raw_handle())) };
    }
}
