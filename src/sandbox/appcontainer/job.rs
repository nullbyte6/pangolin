//! Job object that limits a command and all its children.

use std::{
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    thread::sleep,
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::HANDLE,
        System::JobObjects::{
            CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_JOB_MEMORY,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_UILIMIT_DESKTOP,
            JOB_OBJECT_UILIMIT_DISPLAYSETTINGS, JOB_OBJECT_UILIMIT_EXITWINDOWS,
            JOB_OBJECT_UILIMIT_GLOBALATOMS, JOB_OBJECT_UILIMIT_HANDLES,
            JOB_OBJECT_UILIMIT_READCLIPBOARD, JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS,
            JOB_OBJECT_UILIMIT_WRITECLIPBOARD, JOBOBJECT_BASIC_ACCOUNTING_INFORMATION,
            JOBOBJECT_BASIC_UI_RESTRICTIONS, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOBOBJECTINFOCLASS, JobObjectBasicAccountingInformation, JobObjectBasicUIRestrictions,
            JobObjectExtendedLimitInformation, QueryInformationJobObject, SetInformationJobObject,
            TerminateJobObject,
        },
    },
    core::{PCWSTR, Result},
};

use crate::sandbox::Policy;

/// Time between checks for processes that are still dying.
const PAUSE: Duration = Duration::from_millis(1);

/// Group of processes that share limits and die together.
pub struct Job {
    /// Only handle to the job. Closing it kills every process inside.
    handle: OwnedHandle,
}

impl Job {
    /// Creates a job with the limits of the policy and no access to the clipboard or desktop.
    pub fn new(policy: &Policy) -> Result<Self> {
        let raw: HANDLE = unsafe { CreateJobObjectW(None, PCWSTR::null())? };
        let job: Self = Self {
            handle: unsafe { OwnedHandle::from_raw_handle(raw.0) },
        };

        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION =
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
            | JOB_OBJECT_LIMIT_ACTIVE_PROCESS
            | JOB_OBJECT_LIMIT_JOB_MEMORY;
        limits.BasicLimitInformation.ActiveProcessLimit = policy.processes;
        limits.JobMemoryLimit = policy.memory;
        job.set(JobObjectExtendedLimitInformation, &limits)?;

        let interface: JOBOBJECT_BASIC_UI_RESTRICTIONS = JOBOBJECT_BASIC_UI_RESTRICTIONS {
            UIRestrictionsClass: JOB_OBJECT_UILIMIT_DESKTOP
                | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
                | JOB_OBJECT_UILIMIT_EXITWINDOWS
                | JOB_OBJECT_UILIMIT_GLOBALATOMS
                | JOB_OBJECT_UILIMIT_HANDLES
                | JOB_OBJECT_UILIMIT_READCLIPBOARD
                | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
                | JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
        };
        job.set(JobObjectBasicUIRestrictions, &interface)?;
        Ok(job)
    }

    /// Returns the raw handle, valid while the job is alive.
    pub fn handle(&self) -> HANDLE {
        HANDLE(self.handle.as_raw_handle())
    }

    /// Kills every process in the job and waits until none is left.
    pub fn terminate(&self) -> Result<()> {
        unsafe { TerminateJobObject(self.handle(), 1)? };
        while self.active()? > 0 {
            sleep(PAUSE);
        }
        Ok(())
    }

    /// Returns the number of live processes.
    fn active(&self) -> Result<u32> {
        let mut information: JOBOBJECT_BASIC_ACCOUNTING_INFORMATION =
            JOBOBJECT_BASIC_ACCOUNTING_INFORMATION::default();
        let pointer: *mut JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = &mut information;
        unsafe {
            QueryInformationJobObject(
                Some(self.handle()),
                JobObjectBasicAccountingInformation,
                pointer.cast(),
                size_of::<JOBOBJECT_BASIC_ACCOUNTING_INFORMATION>() as u32,
                None,
            )?
        };
        Ok(information.ActiveProcesses)
    }

    /// Applies one kind of limit. The value must be the structure that the class expects.
    fn set<T>(&self, class: JOBOBJECTINFOCLASS, value: &T) -> Result<()> {
        let pointer: *const T = value;
        unsafe {
            SetInformationJobObject(self.handle(), class, pointer.cast(), size_of::<T>() as u32)
        }
    }
}

impl Drop for Job {
    /// Kills the processes before anything they were using is released.
    fn drop(&mut self) {
        let _: Result<()> = self.terminate();
    }
}
