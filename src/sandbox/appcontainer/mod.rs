//! Windows sandbox: an AppContainer for access control plus a job object for limits.

mod attributes;
mod encoding;
mod interrupt;
mod job;
mod process;
mod profile;
mod stdio;
mod workspace;

use std::{
    io::Result,
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::HANDLE,
        Security::SECURITY_CAPABILITIES,
        System::Threading::{
            CREATE_UNICODE_ENVIRONMENT, CreateProcessW, EXTENDED_STARTUPINFO_PRESENT,
            PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES,
            PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOEXW,
        },
    },
    core::{HSTRING, PCWSTR, PWSTR},
};

use super::{Command, Policy, Process, Sandbox, Size};
use attributes::Attributes;
use encoding::{command_line, environment};
use interrupt::Interrupt;
use job::Job;
use process::AppContainerProcess;
use profile::Profile;
use stdio::{Pipes, PseudoConsole, Stdio};
use workspace::Workspace;

/// Runs each command in its own disposable AppContainer.
pub struct AppContainerSandbox;

impl Sandbox for AppContainerSandbox {
    /// Creates the process already inside the container and the job, so it never runs unprotected.
    ///
    /// It starts in the workspace, or in its private folder without one. Interruptions are
    /// handled before touching any permission. Every buffer passed to the system outlives
    /// the call.
    fn spawn(
        &self,
        command: &Command,
        policy: &Policy,
        terminal: Option<Size>,
    ) -> Result<Box<dyn Process>> {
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

        let stdio: Box<dyn Stdio> = match terminal {
            Some(size) => Box::new(PseudoConsole::new(size)?),
            None => Box::new(Pipes::new()?),
        };
        let jobs: [HANDLE; 1] = [job.handle()];
        let capabilities: [SECURITY_CAPABILITIES; 1] = [profile.capabilities()];

        let mut attributes: Attributes = Attributes::new(3)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_SECURITY_CAPABILITIES, &capabilities)?;
        stdio.attach(&mut attributes)?;
        attributes.set(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;

        let mut startup: STARTUPINFOEXW = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        let flags: PROCESS_CREATION_FLAGS = stdio.configure(&mut startup.StartupInfo);
        startup.lpAttributeList = attributes.list();

        let mut info: PROCESS_INFORMATION = PROCESS_INFORMATION::default();
        unsafe {
            CreateProcessW(
                PCWSTR::null(),
                Some(PWSTR(line.as_mut_ptr())),
                None,
                None,
                terminal.is_none(),
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | flags,
                Some(env.as_ptr().cast()),
                &folder,
                &startup.StartupInfo,
                &mut info,
            )?
        };
        drop(attributes);
        Ok(Box::new(AppContainerProcess::new(
            info, stdio, job, workspace, profile, interrupt,
        )))
    }
}
