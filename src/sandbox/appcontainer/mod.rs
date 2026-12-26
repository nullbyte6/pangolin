//! Windows sandbox: an AppContainer for access control plus a job object for limits.

mod attributes;
mod encoding;
mod grant;
mod interrupt;
mod job;
mod lock;
mod process;
mod profile;
mod stdio;

use std::{
    io::{Error, ErrorKind, Result},
    path::{Path, PathBuf},
};

use windows::{
    Win32::{
        Foundation::HANDLE,
        Security::{PSID, SECURITY_CAPABILITIES},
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
use grant::{Access, Grant};
use interrupt::Interrupt;
use job::Job;
use process::AppContainerProcess;
use profile::Profile;
use stdio::{Pipes, PseudoConsole, Stdio};

/// Runs each command in its own disposable AppContainer.
pub struct AppContainerSandbox;

impl AppContainerSandbox {
    /// Shares the read-only folders of the policy.
    ///
    /// One inside the workspace is rejected: it would still be writable, against what the
    /// user expects.
    fn share(policy: &Policy, workspace: Option<&Path>, sid: PSID) -> Result<Vec<Grant>> {
        let mut grants: Vec<Grant> = Vec::new();
        for path in &policy.read {
            let grant: Grant = Grant::new(path, Access::Read, sid)?;
            if workspace.is_some_and(|workspace: &Path| grant.path().starts_with(workspace)) {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "a read-only folder cannot be inside the workspace",
                ));
            }
            grants.push(grant);
        }
        Ok(grants)
    }
}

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
        let workspace: Option<Grant> = policy
            .workspace
            .as_ref()
            .map(|path: &PathBuf| Grant::new(path, Access::Modify, profile.sid()))
            .transpose()?;
        let mut grants: Vec<Grant> =
            Self::share(policy, workspace.as_ref().map(Grant::path), profile.sid())?;
        let job: Job = Job::new(policy)?;
        let env: Vec<u16> = environment(policy, profile.folder());
        let start: &Path = workspace
            .as_ref()
            .map_or(profile.folder(), |workspace: &Grant| workspace.path());
        let folder: HSTRING = HSTRING::from(start);
        grants.extend(workspace);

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
            info, stdio, job, grants, profile, interrupt,
        )))
    }
}
