//! Disposable AppContainer profile: the identity and private folder of a command.

use std::{
    path::{Path, PathBuf},
    ptr::null_mut,
};

use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree},
        Security::{
            Authorization::ConvertSidToStringSidW,
            CreateWellKnownSid, FreeSid,
            Isolation::{
                CreateAppContainerProfile, DeleteAppContainerProfile, GetAppContainerFolderPath,
            },
            PSID, SECURITY_CAPABILITIES, SECURITY_MAX_SID_SIZE, SID_AND_ATTRIBUTES,
            WinCapabilityInternetClientSid,
        },
        System::Com::CoTaskMemFree,
    },
    core::{GUID, HSTRING, PWSTR, Result},
};

/// Attribute that turns a capability on.
const ENABLED: u32 = 4;

/// AppContainer that exists only while its command runs.
pub struct Profile {
    /// Random name. The identifier derives from it, so it must never repeat: a new container
    /// would inherit any permission left behind by an old one.
    name: HSTRING,
    /// Security identifier that Windows assigned to the container.
    sid: PSID,
    /// Private folder of the command.
    folder: PathBuf,
    /// Memory of the internet capability identifier, or `None` without network.
    /// Boxed so that its address never changes.
    _internet: Option<Box<[u32]>>,
    /// Capabilities granted to the container.
    capabilities: Vec<SID_AND_ATTRIBUTES>,
}

impl Profile {
    /// Creates a new container.
    ///
    /// Windows rejects an empty list of capabilities, so none is passed in that case.
    pub fn new(network: bool) -> Result<Self> {
        let name: HSTRING = HSTRING::from(format!("pangolin.{:032x}", GUID::new()?.to_u128()));
        let mut internet: Option<Box<[u32]>> = network.then(Self::internet).transpose()?;
        let capabilities: Vec<SID_AND_ATTRIBUTES> = internet
            .iter_mut()
            .map(|sid: &mut Box<[u32]>| SID_AND_ATTRIBUTES {
                Sid: PSID(sid.as_mut_ptr().cast()),
                Attributes: ENABLED,
            })
            .collect();

        let granted: Option<&[SID_AND_ATTRIBUTES]> =
            (!capabilities.is_empty()).then_some(capabilities.as_slice());
        let sid: PSID = unsafe { CreateAppContainerProfile(&name, &name, &name, granted)? };
        let mut profile: Self = Self {
            name,
            sid,
            folder: PathBuf::new(),
            _internet: internet,
            capabilities,
        };
        profile.folder = profile.find_folder()?;
        Ok(profile)
    }

    /// Returns the security identifier, valid while the profile is alive.
    pub fn sid(&self) -> PSID {
        self.sid
    }

    /// Returns the private folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// Describes the container for process creation. Valid while the profile is alive.
    ///
    /// Without capabilities the pointer must be null, or Windows rejects the process.
    pub fn capabilities(&self) -> SECURITY_CAPABILITIES {
        let granted: *mut SID_AND_ATTRIBUTES = if self.capabilities.is_empty() {
            null_mut()
        } else {
            self.capabilities.as_ptr().cast_mut()
        };
        SECURITY_CAPABILITIES {
            AppContainerSid: self.sid,
            Capabilities: granted,
            CapabilityCount: self.capabilities.len() as u32,
            Reserved: 0,
        }
    }

    /// Builds the identifier of the capability that allows outgoing connections.
    fn internet() -> Result<Box<[u32]>> {
        let mut size: u32 = SECURITY_MAX_SID_SIZE;
        let mut buffer: Box<[u32]> =
            vec![0; (size as usize).div_ceil(size_of::<u32>())].into_boxed_slice();
        unsafe {
            CreateWellKnownSid(
                WinCapabilityInternetClientSid,
                None,
                Some(PSID(buffer.as_mut_ptr().cast())),
                &mut size,
            )?
        };
        Ok(buffer)
    }

    /// Asks Windows for the private folder and frees the strings that it allocates.
    fn find_folder(&self) -> Result<PathBuf> {
        let mut text: PWSTR = PWSTR::null();
        unsafe { ConvertSidToStringSidW(self.sid, &mut text)? };
        let result: Result<PWSTR> = unsafe { GetAppContainerFolderPath(text) };
        unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
        let path: PWSTR = result?;
        let folder: PathBuf = PathBuf::from(unsafe { path.to_hstring() }.to_os_string());
        unsafe { CoTaskMemFree(Some(path.0.cast())) };
        Ok(folder)
    }
}

impl Drop for Profile {
    /// Deletes the container together with its folder.
    fn drop(&mut self) {
        let _: Result<()> = unsafe { DeleteAppContainerProfile(&self.name) };
        unsafe { FreeSid(self.sid) };
    }
}
