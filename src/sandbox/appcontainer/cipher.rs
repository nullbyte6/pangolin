//! Authenticated encryption that needs both a password and the account of the user.
//!
//! The data is encrypted with AES-256-GCM and a new key each time. That key is encrypted
//! with another one derived from the password, and the result is protected by Windows with
//! DPAPI. So a stolen file does not even allow guessing passwords, and a program running as
//! the user still needs the password.

use std::{
    io::{Error, ErrorKind, Result},
    ptr::null_mut,
    slice::from_raw_parts,
};

use argon2::{Algorithm, Argon2, Params, Version};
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
use zeroize::Zeroizing;

/// Bytes of an AES-256 key.
const KEY: usize = 32;
/// Bytes of the tag that detects changes.
const TAG: usize = 16;
/// Bytes of the random start of each encryption.
const NONCE: usize = 12;
/// Bytes of the random value that makes equal passwords give different keys.
const SALT: usize = 16;
/// Bytes of a length.
const LENGTH: usize = 4;
/// Beginning of every file, which identifies the format and the cost of the derivation.
const MAGIC: &[u8] = b"PGLN1";
/// Memory in KiB that each attempt to guess the password needs.
const MEMORY: u32 = 64 * 1024;
/// Passes over that memory.
const PASSES: u32 = 3;

/// Key derived from a password. The password itself is not kept.
pub struct Secret {
    /// Random value used in the derivation.
    salt: [u8; SALT],
    /// Derived key.
    key: Zeroizing<[u8; KEY]>,
}

impl Secret {
    /// Derives the key for new data.
    pub fn create(password: &str) -> Result<Self> {
        Self::derive(password, random()?)
    }

    /// Derives the key of existing data and checks that the password is correct.
    pub fn open(password: &str, data: &[u8]) -> Result<Self> {
        let parts: Parts = Parts::split(data)?;
        let secret: Self = Self::derive(password, parts.salt)?;
        secret.unwrap(parts.wrapped)?;
        Ok(secret)
    }

    /// Encrypts data with a new key.
    pub fn encrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        let key: Zeroizing<[u8; KEY]> = Zeroizing::new(random()?);
        let wrapped: Vec<u8> = protect(&seal(&*self.key, &*key)?)?;
        let mut result: Vec<u8> = Vec::new();
        result.extend(MAGIC);
        result.extend(self.salt);
        result.extend((wrapped.len() as u32).to_le_bytes());
        result.extend(wrapped);
        result.append(&mut seal(&*key, data)?);
        Ok(result)
    }

    /// Decrypts data and fails if it was altered.
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        let parts: Parts = Parts::split(data)?;
        let key: Zeroizing<Vec<u8>> = self.unwrap(parts.wrapped)?;
        unseal(&key, parts.sealed).map_err(|_| damaged())
    }

    /// Runs the slow derivation.
    fn derive(password: &str, salt: [u8; SALT]) -> Result<Self> {
        let params: Params = Params::new(MEMORY, PASSES, 1, Some(KEY)).map_err(Error::other)?;
        let mut key: Zeroizing<[u8; KEY]> = Zeroizing::new([0; KEY]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(password.as_bytes(), &salt, key.as_mut_slice())
            .map_err(Error::other)?;
        Ok(Self { salt, key })
    }

    /// Recovers the key of the data.
    fn unwrap(&self, wrapped: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let sealed: Vec<u8> = unprotect(wrapped).map_err(|_| damaged())?;
        let key: Vec<u8> = unseal(&*self.key, &sealed)
            .map_err(|_| Error::new(ErrorKind::PermissionDenied, "wrong password"))?;
        Ok(Zeroizing::new(key))
    }
}

/// Sections of an encrypted file.
struct Parts<'a> {
    /// Random value of the derivation.
    salt: [u8; SALT],
    /// Protected key.
    wrapped: &'a [u8],
    /// Encrypted data.
    sealed: &'a [u8],
}

impl<'a> Parts<'a> {
    /// Finds the sections, without checking their content.
    fn split(data: &'a [u8]) -> Result<Self> {
        let rest: &[u8] = data.strip_prefix(MAGIC).ok_or_else(damaged)?;
        let (salt, rest): (&[u8; SALT], &[u8]) = rest.split_first_chunk().ok_or_else(damaged)?;
        let (length, rest): (&[u8; LENGTH], &[u8]) =
            rest.split_first_chunk().ok_or_else(damaged)?;
        let (wrapped, sealed): (&[u8], &[u8]) = rest
            .split_at_checked(u32::from_le_bytes(*length) as usize)
            .ok_or_else(damaged)?;
        Ok(Self {
            salt: *salt,
            wrapped,
            sealed,
        })
    }
}

/// Encrypts a block and puts its nonce and tag in front.
fn seal(key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    let mut nonce: [u8; NONCE] = random()?;
    let mut tag: [u8; TAG] = [0; TAG];
    let encrypted: Vec<u8> = Key::new(key)?.run(data, &mut nonce, &mut tag, Direction::Encrypt)?;
    let mut result: Vec<u8> = Vec::with_capacity(NONCE + TAG + encrypted.len());
    result.extend(nonce);
    result.extend(tag);
    result.extend(encrypted);
    Ok(result)
}

/// Decrypts a block made by `seal`.
fn unseal(key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    let (nonce, rest): (&[u8; NONCE], &[u8]) = data.split_first_chunk().ok_or_else(damaged)?;
    let (tag, encrypted): (&[u8; TAG], &[u8]) = rest.split_first_chunk().ok_or_else(damaged)?;
    Key::new(key)?.run(
        encrypted,
        &mut nonce.clone(),
        &mut tag.clone(),
        Direction::Decrypt,
    )
}

/// Returns random bytes from the system.
fn random<const SIZE: usize>() -> Result<[u8; SIZE]> {
    let mut bytes: [u8; SIZE] = [0; SIZE];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()?;
    Ok(bytes)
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
    fn run(
        &self,
        data: &[u8],
        nonce: &mut [u8; NONCE],
        tag: &mut [u8; TAG],
        direction: Direction,
    ) -> Result<Vec<u8>> {
        if u32::try_from(data.len()).is_err() {
            return Err(Error::new(
                ErrorKind::FileTooLarge,
                "the profile is too large",
            ));
        }
        let mode: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32,
            dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_mut_ptr(),
            cbNonce: NONCE as u32,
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
