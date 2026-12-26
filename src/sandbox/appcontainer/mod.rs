//! Windows sandbox: an AppContainer for access control plus a job object for limits.

mod attributes;
mod encoding;
mod interrupt;
mod job;
mod process;
mod profile;
mod workspace;

use std::{
    fs::File,
    io::{PipeReader, PipeWriter, Result, pipe},
    os::windows::io::AsRawHandle,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::{HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation},
        Security::SECURITY_CAPABILITIES,
        System::Threading::{
            CREATE_NO_WINDOW, CREATE_UNICODE_ENVIRONMENT, CreateProcessW,
            EXTENDED_STARTUPINFO_PRESENT, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
            PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
            PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOEXW,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

use super::{Command, Policy, Process, Sandbox};
use attributes::Attributes;
use encoding::{command_line, environment};
use interrupt::Interrupt;
use job::Job;
use process::AppContainerProcess;
use profile::Profile;
use workspace::Workspace;

/// Runs each command in its own disposable AppContainer.
pub struct AppContainerSandbox;

impl AppContainerSandbox {
    /// Lets the child inherit a handle. The handle list keeps every other handle private.
    fn inheritable(source: &impl AsRawHandle) -> Result<HANDLE> {
        let handle: HANDLE = HANDLE(source.as_raw_handle());
        unsafe { SetHandleInformation(handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT)? };
        Ok(handle)
    }
}

impl Sandbox for AppContainerSandbox {
    /// Creates the process already inside the container and the job, so it never runs unprotected.
    ///
    /// The command gets no console and no input: sharing the console would let it type
    /// into the user's shell. It starts in the workspace, or in its private folder without one.
    /// Interruptions are handled before touching any permission. Every buffer passed to the system outlives the call.
    fn spawn(&self, command: &Command, policy: &Policy) -> Result<Box<dyn Process>> {
        let mut line: Vec<u16> = command_line(command)?;
        let interrupt: Interrupt = Interrupt::new()?;
        let profile: Profile = Profile::new(policy.network)?;
        let workspace: Option<Workspace> = policy
            .workspace
            .as_ref()
            .map(|path: &PathBuf| Workspace::new(path, profile.sid()))
            .transpose()?;
        let job: Job = Job::new(policy)?;
        let env: Vec<u16> = environment(policy, profile.folder());
        let start: &Path = workspace
            .as_ref()
            .map_or(profile.folder(), |workspace: &Workspace| workspace.path());
        let folder: HSTRING = HSTRING::from(start);

        let input: File = File::open("NUL")?;
        let (reader, writer): (PipeReader, PipeWriter) = pipe()?;
        let handles: [HANDLE; 2] = [Self::inheritable(&input)?, Self::inheritable(&writer)?];
        let jobs: [HANDLE; 1] = [job.handle()];
        let capabilities: [SECURITY_CAPABILITIES; 1] = [profile.capabilities()];

        let mut attributes: Attributes = Attributes::new(3)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &capabilities)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &handles)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;

        let mut startup: STARTUPINFOEXW = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.StartupInfo.hStdInput = handles[0];
        startup.StartupInfo.hStdOutput = handles[1];
        startup.StartupInfo.hStdError = handles[1];
        startup.lpAttributeList = attributes.list();

        let mut info: PROCESS_INFORMATION = PROCESS_INFORMATION::default();
        unsafe {
            CreateProcessW(
                PCWSTR::null(),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                true,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | CREATE_NO_WINDOW,
                Some(env.as_ptr().cast()),
                &folder,
                &startup.StartupInfo,
                &mut info,
            )?
        };
        Ok(Box::new(AppContainerProcess::new(
            info, reader, job, workspace, profile, interrupt,
        )))
    }
}
