//! Windows sandbox: an AppContainer for access control plus a job object for limits.

mod attributes;
mod cipher;
mod encoding;
mod grant;
mod home;
mod interrupt;
mod job;
mod lock;
mod process;
mod profile;
mod stdio;
mod vault;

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

use super::{Account, Command, Password, Policy, Process, Sandbox, Size};
use attributes::Attributes;
use encoding::{command_line, environment};
use grant::{Access, Grant};
use home::Home;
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
    /// One inside a writable folder is rejected: it would still be writable, against what
    /// the user expects.
    fn share(policy: &Policy, writable: &[Grant], sid: PSID) -> Result<Vec<Grant>> {
        let mut grants: Vec<Grant> = Vec::new();
        for path in &policy.read {
            let grant: Grant = Grant::new(path, Access::Read, sid)?;
            if writable
                .iter()
                .any(|parent: &Grant| grant.path().starts_with(parent.path()))
            {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "a read-only folder cannot be inside the workspace or the profile",
                ));
            }
            grants.push(grant);
        }
        Ok(grants)
    }
}

impl Sandbox for AppContainerSandbox {
    /// Looks for the encrypted file of the profile.
    fn has_profile(&self, name: &str) -> Result<bool> {
        Home::exists(name)
    }

    /// Encrypts the file of the profile again.
    fn change_password(&self, account: &Account, password: &Password) -> Result<()> {
        Home::change_password(account, password)
    }

    /// Creates the process already inside the container and the job, so it never runs unprotected.
    ///
    /// It starts in the workspace, or in its home without one. The home is the folder of the
    /// profile, or a private one that is deleted at the end. Interruptions are handled
    /// before touching any permission. Every buffer passed to the system outlives the call.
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
        let persistent: Option<Home> = policy.profile.as_ref().map(Home::new).transpose()?;
        let shared: Option<Grant> = persistent
            .as_ref()
            .map(|home: &Home| Grant::new(home.path(), Access::Modify, profile.sid()))
            .transpose()?;
        let home: PathBuf = shared
            .as_ref()
            .map_or(profile.folder(), Grant::path)
            .to_path_buf();
        let start: &Path = workspace.as_ref().map_or(home.as_path(), Grant::path);
        let folder: HSTRING = HSTRING::from(start);
        let mut grants: Vec<Grant> = workspace.into_iter().chain(shared).collect();
        grants.extend(Self::share(policy, &grants, profile.sid())?);
        let job: Job = Job::new(policy)?;
        let env: Vec<u16> = environment(policy, &home);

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
            info, stdio, job, grants, persistent, profile, interrupt,
        )))
    }
}
