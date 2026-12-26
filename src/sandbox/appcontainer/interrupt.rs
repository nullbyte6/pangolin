//! Reaction to Ctrl+C and to the console closing, so that cleanup always runs.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread::sleep,
    time::Duration,
};

use windows::{
    Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler},
    core::{BOOL, Result},
};

/// Whether the user interrupted the current command.
static INTERRUPTED: AtomicBool = AtomicBool::new(false);
/// Longer than the time Windows gives a program to close.
const GRACE: Duration = Duration::from_secs(30);

/// While alive, turns interruptions into a flag instead of an immediate exit.
pub struct Interrupt;

impl Interrupt {
    /// Installs the handler and forgets interruptions of previous commands.
    pub fn new() -> Result<Self> {
        INTERRUPTED.store(false, Ordering::Relaxed);
        unsafe { SetConsoleCtrlHandler(Some(Self::handle), true)? };
        Ok(Self)
    }

    /// Returns whether the user asked to stop.
    pub fn requested(&self) -> bool {
        INTERRUPTED.load(Ordering::Relaxed)
    }

    /// Records the interruption.
    ///
    /// When the console closes, Windows ends the program as soon as this returns, so it
    /// waits here while the main thread cleans up and exits.
    unsafe extern "system" fn handle(event: u32) -> BOOL {
        INTERRUPTED.store(true, Ordering::Relaxed);
        if event != CTRL_C_EVENT && event != CTRL_BREAK_EVENT {
            sleep(GRACE);
        }
        BOOL::from(true)
    }
}

impl Drop for Interrupt {
    /// Removes the handler.
    fn drop(&mut self) {
        let _: Result<()> = unsafe { SetConsoleCtrlHandler(Some(Self::handle), false) };
    }
}
