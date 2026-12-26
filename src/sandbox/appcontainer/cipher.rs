//! Authenticated encryption tied to the account of the user.
//!
//! The data is encrypted with AES-256-GCM and a new key each time. Windows then protects
//! that key with DPAPI, which would be too slow for the data itself. The result has the
//! length of the protected key, the protected key, the tag and the encrypted data.

use std::{
    io::{Error, ErrorKind, Result},
    ptr::null_mut,
    slice::from_raw_parts,
};

use windows::{
    Win32::{
        Foundation::{HLOCAL, LocalFree, NTSTATUS},
        Security::Cryptography::{
            BCRYPT_AES_GCM_ALG_HANDLE, BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO,
            BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION, BCRYPT_FLAGS, BCRYPT_KEY_HANDLE,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptDecrypt, BCryptDestroyKey, BCryptEncrypt,
            BCryptGenRandom, BCryptGenerateSymmetricKey, CRYPT_INTEGER_BLOB,
            CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    },
    core::{PCWSTR, Result as WindowsResult},
};

/// Bytes of an AES-256 key.
const KEY: usize = 32;
/// Bytes of the tag that detects changes.
const TAG: usize = 16;
/// Bytes of the length written at the beginning.
const LENGTH: usize = 4;
/// Starting value of the cipher. It can be constant because no key is used twice.
const NONCE: [u8; 12] = [0; 12];

/// Encrypts data so that only the same Windows account can read it.
pub fn encrypt(data: &[u8]) -> Result<Vec<u8>> {
    let mut secret: [u8; KEY] = [0; KEY];
    unsafe { BCryptGenRandom(None, &mut secret, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()?;
    let wrapped: Vec<u8> = protect(&secret)?;
    let mut tag: [u8; TAG] = [0; TAG];
    let encrypted: Vec<u8> = Key::new(&secret)?.run(data, &mut tag, Direction::Encrypt)?;

    let mut result: Vec<u8> = Vec::with_capacity(LENGTH + wrapped.len() + TAG + encrypted.len());
    result.extend((wrapped.len() as u32).to_le_bytes());
    result.extend(wrapped);
    result.extend(tag);
    result.extend(encrypted);
    Ok(result)
}

/// Decrypts data. Fails if it was altered or belongs to another account.
pub fn decrypt(data: &[u8]) -> Result<Vec<u8>> {
    let (length, rest): (&[u8; LENGTH], &[u8]) = data.split_first_chunk().ok_or_else(damaged)?;
    let (wrapped, rest): (&[u8], &[u8]) = rest
        .split_at_checked(u32::from_le_bytes(*length) as usize)
        .ok_or_else(damaged)?;
    let (tag, encrypted): (&[u8; TAG], &[u8]) = rest.split_first_chunk().ok_or_else(damaged)?;
    let secret: Vec<u8> = unprotect(wrapped).map_err(|_| damaged())?;
    let mut tag: [u8; TAG] = *tag;
    Key::new(&secret)?
        .run(encrypted, &mut tag, Direction::Decrypt)
        .map_err(|_| damaged())
}

/// Builds the error for data that cannot be decrypted.
fn damaged() -> Error {
    Error::new(
        ErrorKind::InvalidData,
        "the profile is damaged or belongs to another account",
    )
}

/// What to do with the data.
enum Direction {
    /// Turn it into its encrypted form and write the tag.
    Encrypt,
    /// Recover it and check the tag.
    Decrypt,
}

/// Key loaded in the system.
struct Key {
    /// System handle.
    handle: BCRYPT_KEY_HANDLE,
}

impl Key {
    /// Loads a key.
    fn new(secret: &[u8]) -> Result<Self> {
        let mut handle: BCRYPT_KEY_HANDLE = BCRYPT_KEY_HANDLE::default();
        unsafe {
            BCryptGenerateSymmetricKey(BCRYPT_AES_GCM_ALG_HANDLE, &mut handle, None, secret, 0)
        }
        .ok()?;
        Ok(Self { handle })
    }

    /// Processes all the data at once.
    fn run(&self, data: &[u8], tag: &mut [u8; TAG], direction: Direction) -> Result<Vec<u8>> {
        if u32::try_from(data.len()).is_err() {
            return Err(Error::new(
                ErrorKind::FileTooLarge,
                "the profile is too large",
            ));
        }
        let mut nonce: [u8; NONCE.len()] = NONCE;
        let mode: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_mut_ptr(),
            cbNonce: nonce.len() as u32,
            pbTag: tag.as_mut_ptr(),
            cbTag: TAG as u32,
            ..Default::default()
        };
        let pointer: *const BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO = &mode;
        let mut output: Vec<u8> = vec![0; data.len()];
        let mut written: u32 = 0;
        let status: NTSTATUS = unsafe {
            match direction {
                Direction::Encrypt => BCryptEncrypt(
                    self.handle,
                    Some(data),
                    Some(pointer.cast()),
                    None,
                    Some(&mut output),
                    &mut written,
                    BCRYPT_FLAGS::default(),
                ),
                Direction::Decrypt => BCryptDecrypt(
                    self.handle,
                    Some(data),
                    Some(pointer.cast()),
                    None,
                    Some(&mut output),
                    &mut written,
                    BCRYPT_FLAGS::default(),
                ),
            }
        };
        status.ok()?;
        output.truncate(written as usize);
        Ok(output)
    }
}

impl Drop for Key {
    /// Removes the key from the system.
    fn drop(&mut self) {
        let _: NTSTATUS = unsafe { BCryptDestroyKey(self.handle) };
    }
}

/// Protects a key with the account of the user.
fn protect(key: &[u8]) -> Result<Vec<u8>> {
    let input: CRYPT_INTEGER_BLOB = blob(key);
    let mut output: CRYPT_INTEGER_BLOB = blob(&[]);
    let result: WindowsResult<()> = unsafe {
        CryptProtectData(
            &input,
            PCWSTR::null(),
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    result?;
    Ok(collect(output))
}

/// Recovers a protected key.
fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
    let input: CRYPT_INTEGER_BLOB = blob(data);
    let mut output: CRYPT_INTEGER_BLOB = blob(&[]);
    let result: WindowsResult<()> = unsafe {
        CryptUnprotectData(
            &input,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    result?;
    Ok(collect(output))
}

/// Describes a small block of memory that the system only reads.
fn blob(data: &[u8]) -> CRYPT_INTEGER_BLOB {
    CRYPT_INTEGER_BLOB {
        cbData: data.len() as u32,
        pbData: if data.is_empty() {
            null_mut()
        } else {
            data.as_ptr().cast_mut()
        },
    }
}

/// Copies a block allocated by the system and frees it.
fn collect(block: CRYPT_INTEGER_BLOB) -> Vec<u8> {
    let data: Vec<u8> = unsafe { from_raw_parts(block.pbData, block.cbData as usize) }.to_vec();
    unsafe { LocalFree(Some(HLOCAL(block.pbData.cast()))) };
    data
}
