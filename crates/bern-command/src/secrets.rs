//! Secrets the application keeps for the user, such as a sign-in token, in
//! the system's credential store: the Keychain on macOS, iOS and watchOS,
//! per-user DPAPI encrypted files on Windows (with lazy migration from legacy
//! Credential Manager entries), the Secret Service on Linux, and Android
//! Keystore on Android. They stay out of plain application settings files, so
//! copying or syncing those never carries a readable secret along.
//!
//! Each secret is stored under the application's identity and a simple
//! name. Engines without a host, such as tests, keep their secrets in memory
//! for the life of the process. Where the system has no credential store
//! Bern can reach (tvOS and the browser for now), reading finds
//! nothing and writing fails with `secrets_unavailable`.

use bern_protocol::CommandError;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Secrets of an engine without a host.
static MEMORY: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();

fn memory() -> std::sync::MutexGuard<'static, HashMap<String, String>> {
    MEMORY
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn checked(name: &str) -> Result<(), CommandError> {
    let valid = !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if valid {
        Ok(())
    } else {
        Err(CommandError::new(
            "invalid_secret_name",
            "secret names are simple names",
        ))
    }
}

/// The secret saved as `name`, if there is one.
pub fn read(name: &str) -> Result<Option<String>, CommandError> {
    checked(name)?;
    match crate::storage::application_id() {
        Some(service) => system::read(service, name),
        None => Ok(memory().get(name).cloned()),
    }
}

/// Save `value` as the secret `name`, replacing what was saved before.
pub fn write(name: &str, value: &str) -> Result<(), CommandError> {
    checked(name)?;
    match crate::storage::application_id() {
        Some(service) => system::write(service, name, value),
        None => {
            memory().insert(name.into(), value.into());
            Ok(())
        }
    }
}

/// Forget the secret `name`; forgetting one that was never saved succeeds.
pub fn delete(name: &str) -> Result<(), CommandError> {
    checked(name)?;
    match crate::storage::application_id() {
        Some(service) => system::delete(service, name),
        None => {
            memory().remove(name);
            Ok(())
        }
    }
}

#[cfg(any(
    target_os = "macos",
    target_os = "ios",
    target_os = "watchos",
    target_os = "windows",
    target_os = "linux",
    test
))]
fn failed(error: impl std::fmt::Display) -> CommandError {
    CommandError::new("secrets_failed", error.to_string())
}

/// On macOS, the legacy login keychain prompts per item whenever an ad-hoc
/// binary is rebuilt. Aggregating an application's secrets into a single
/// reserved vault entry (`bern:secrets:v1`, which cannot collide with user
/// names rejected by [`checked`]) plus an in-process cache collapses N prompts
/// into at most one, while lazily migrating and cleaning up older standalone
/// entries.
#[cfg(any(target_os = "macos", test))]
mod vault {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::collections::{BTreeMap, BTreeSet};

    /// Reserved account name for the aggregated vault entry. Contains `:`,
    /// which [`checked`] rejects for user secret names so collisions cannot occur.
    pub const VAULT_ACCOUNT: &str = "bern:secrets:v1";

    #[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
    struct Vault {
        #[serde(default)]
        values: BTreeMap<String, String>,
        #[serde(default)]
        checked: BTreeSet<String>,
    }

    struct CachedVault {
        persisted: bool,
        vault: Vault,
    }

    pub trait KeychainBackend {
        fn get(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>, CommandError>;
        fn set(&self, service: &str, account: &str, value: &[u8]) -> Result<(), CommandError>;
        fn delete(&self, service: &str, account: &str) -> Result<(), CommandError>;
    }

    pub struct VaultStore<B> {
        backend: B,
        cache: Mutex<HashMap<String, CachedVault>>,
    }

    impl<B: KeychainBackend> VaultStore<B> {
        pub fn new(backend: B) -> Self {
            Self {
                backend,
                cache: Mutex::new(HashMap::new()),
            }
        }

        fn save(&self, service: &str, vault: &Vault) -> Result<(), CommandError> {
            let bytes = serde_json::to_vec(vault).map_err(failed)?;
            self.backend.set(service, VAULT_ACCOUNT, &bytes)
        }

        fn load_locked<'a>(
            &self,
            cache: &'a mut HashMap<String, CachedVault>,
            service: &str,
        ) -> Result<&'a mut CachedVault, CommandError> {
            if !cache.contains_key(service) {
                let loaded = match self.backend.get(service, VAULT_ACCOUNT)? {
                    Some(bytes) => {
                        let vault: Vault = serde_json::from_slice(&bytes).map_err(failed)?;
                        CachedVault {
                            persisted: true,
                            vault,
                        }
                    }
                    None => CachedVault {
                        persisted: false,
                        vault: Vault::default(),
                    },
                };
                cache.insert(service.to_string(), loaded);
            }
            Ok(cache.get_mut(service).expect("just inserted"))
        }

        pub fn read(&self, service: &str, name: &str) -> Result<Option<String>, CommandError> {
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let entry = self.load_locked(&mut cache, service)?;
            if let Some(value) = entry.vault.values.get(name) {
                return Ok(Some(value.clone()));
            }
            if entry.vault.checked.contains(name) {
                return Ok(None);
            }
            match self.backend.get(service, name)? {
                Some(bytes) => {
                    let value = String::from_utf8(bytes).map_err(failed)?;
                    let mut next = entry.vault.clone();
                    next.values.insert(name.to_string(), value.clone());
                    next.checked.insert(name.to_string());
                    self.save(service, &next)?;
                    let _ = self.backend.delete(service, name);
                    entry.persisted = true;
                    entry.vault = next;
                    Ok(Some(value))
                }
                None => {
                    entry.vault.checked.insert(name.to_string());
                    if entry.persisted {
                        let _ = self.save(service, &entry.vault);
                    }
                    Ok(None)
                }
            }
        }

        pub fn write(&self, service: &str, name: &str, value: &str) -> Result<(), CommandError> {
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let entry = self.load_locked(&mut cache, service)?;
            let mut next = entry.vault.clone();
            next.values.insert(name.to_string(), value.to_string());
            next.checked.insert(name.to_string());
            self.save(service, &next)?;
            let _ = self.backend.delete(service, name);
            entry.persisted = true;
            entry.vault = next;
            Ok(())
        }

        pub fn delete(&self, service: &str, name: &str) -> Result<(), CommandError> {
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let entry = self.load_locked(&mut cache, service)?;
            let mut next = entry.vault.clone();
            let removed = next.values.remove(name).is_some();
            next.checked.insert(name.to_string());
            self.backend.delete(service, name)?;
            let mut persisted = entry.persisted;
            if persisted {
                if next.values.is_empty() {
                    self.backend.delete(service, VAULT_ACCOUNT)?;
                    persisted = false;
                } else if removed {
                    self.save(service, &next)?;
                }
            }
            entry.persisted = persisted;
            entry.vault = next;
            Ok(())
        }
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::vault::{KeychainBackend, VaultStore};
    use super::*;
    use security_framework::passwords;

    /// `errSecItemNotFound`.
    const NOT_FOUND: i32 = -25300;

    struct MacosKeychain;

    impl KeychainBackend for MacosKeychain {
        fn get(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>, CommandError> {
            match passwords::get_generic_password(service, account) {
                Ok(bytes) => Ok(Some(bytes)),
                Err(error) if error.code() == NOT_FOUND => Ok(None),
                Err(error) => Err(failed(error)),
            }
        }

        fn set(&self, service: &str, account: &str, value: &[u8]) -> Result<(), CommandError> {
            passwords::set_generic_password(service, account, value).map_err(failed)
        }

        fn delete(&self, service: &str, account: &str) -> Result<(), CommandError> {
            match passwords::delete_generic_password(service, account) {
                Err(error) if error.code() != NOT_FOUND => Err(failed(error)),
                _ => Ok(()),
            }
        }
    }

    static STORE: OnceLock<VaultStore<MacosKeychain>> = OnceLock::new();

    fn store() -> &'static VaultStore<MacosKeychain> {
        STORE.get_or_init(|| VaultStore::new(MacosKeychain))
    }

    pub fn read(service: &str, name: &str) -> Result<Option<String>, CommandError> {
        store().read(service, name)
    }

    pub fn write(service: &str, name: &str, value: &str) -> Result<(), CommandError> {
        store().write(service, name, value)
    }

    pub fn delete(service: &str, name: &str) -> Result<(), CommandError> {
        store().delete(service, name)
    }
}

#[cfg(any(target_os = "ios", target_os = "watchos"))]
mod system {
    use super::*;
    use security_framework::passwords;

    /// `errSecItemNotFound`.
    const NOT_FOUND: i32 = -25300;

    pub fn read(service: &str, name: &str) -> Result<Option<String>, CommandError> {
        match passwords::get_generic_password(service, name) {
            Ok(bytes) => String::from_utf8(bytes).map(Some).map_err(failed),
            Err(error) if error.code() == NOT_FOUND => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }

    pub fn write(service: &str, name: &str, value: &str) -> Result<(), CommandError> {
        passwords::set_generic_password(service, name, value.as_bytes()).map_err(failed)
    }

    pub fn delete(service: &str, name: &str) -> Result<(), CommandError> {
        match passwords::delete_generic_password(service, name) {
            Err(error) if error.code() != NOT_FOUND => Err(failed(error)),
            _ => Ok(()),
        }
    }
}

/// On Windows, Credential Manager enforces a 2560-byte blob limit, which rejects
/// larger secrets such as multi-account cookies or structured credential
/// payloads. Encrypting each secret with per-user DPAPI (`CryptProtectData`,
/// bound to the application ID and secret name via `OptionalEntropy`) and
/// storing the ciphertext atomically under the application's non-roaming local
/// data directory removes that size cap while staying bound to the current
/// Windows user with zero prompts. Existing Credential Manager entries are
/// lazily migrated on read and cleaned up on read, write, and delete.
#[cfg(any(target_os = "windows", all(test, not(target_arch = "wasm32"))))]
mod dpapi {
    use super::*;
    use std::path::{Path, PathBuf};

    const FILE_MAGIC: &[u8] = b"BERNDPAPI\x01";
    const PAYLOAD_VERSION: u8 = 1;

    pub trait DpapiCrypto {
        fn protect(&self, plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, CommandError>;
        fn unprotect(&self, ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, CommandError>;
    }

    pub trait LegacyStore {
        fn get(&self, service: &str, name: &str) -> Result<Option<String>, CommandError>;
        fn delete(&self, service: &str, name: &str) -> Result<(), CommandError>;
    }

    pub struct DpapiStore<C, L> {
        crypto: C,
        legacy: L,
        lock: Mutex<()>,
    }

    impl<C: DpapiCrypto, L: LegacyStore> DpapiStore<C, L> {
        pub fn new(crypto: C, legacy: L) -> Self {
            Self {
                crypto,
                legacy,
                lock: Mutex::new(()),
            }
        }

        fn secret_path(dir: &Path, service: &str, name: &str) -> PathBuf {
            let mut key = Vec::with_capacity(service.len() + 1 + name.len());
            key.extend_from_slice(service.as_bytes());
            key.push(0);
            key.extend_from_slice(name.as_bytes());
            dir.join(format!("{}.dpapi", sha256_hex(&key)))
        }

        fn entropy(service: &str, name: &str) -> Vec<u8> {
            let prefix = b"bern:secrets:dpapi:v1\0";
            let mut buf = Vec::with_capacity(prefix.len() + service.len() + 1 + name.len());
            buf.extend_from_slice(prefix);
            buf.extend_from_slice(service.as_bytes());
            buf.push(0);
            buf.extend_from_slice(name.as_bytes());
            buf
        }

        fn write_file(
            &self,
            dir: &Path,
            service: &str,
            name: &str,
            value: &str,
        ) -> Result<(), CommandError> {
            // Prefix a 1-byte payload version so DPAPI never receives a 0-byte input blob,
            // allowing empty-string secrets without hitting Win32 edge cases.
            let mut framed = Vec::with_capacity(1 + value.len());
            framed.push(PAYLOAD_VERSION);
            framed.extend_from_slice(value.as_bytes());
            let entropy = Self::entropy(service, name);
            let ciphertext = self.crypto.protect(&framed, &entropy)?;
            let mut file_bytes = Vec::with_capacity(FILE_MAGIC.len() + ciphertext.len());
            file_bytes.extend_from_slice(FILE_MAGIC);
            file_bytes.extend_from_slice(&ciphertext);
            let path = Self::secret_path(dir, service, name);
            crate::storage::write_atomic(&path, &file_bytes).map_err(failed)
        }

        fn read_file(
            &self,
            dir: &Path,
            service: &str,
            name: &str,
        ) -> Result<Option<String>, CommandError> {
            let path = Self::secret_path(dir, service, name);
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(error) => return Err(failed(error)),
            };
            let ciphertext = bytes
                .strip_prefix(FILE_MAGIC)
                .ok_or_else(|| failed("invalid DPAPI secret file header"))?;
            let entropy = Self::entropy(service, name);
            let plaintext = self.crypto.unprotect(ciphertext, &entropy)?;
            let (&version, payload) = plaintext
                .split_first()
                .ok_or_else(|| failed("empty DPAPI secret payload"))?;
            if version != PAYLOAD_VERSION {
                return Err(failed("unsupported DPAPI secret payload version"));
            }
            String::from_utf8(payload.to_vec())
                .map(Some)
                .map_err(failed)
        }

        pub fn read(
            &self,
            dir: &Path,
            service: &str,
            name: &str,
        ) -> Result<Option<String>, CommandError> {
            let _guard = self
                .lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(value) = self.read_file(dir, service, name)? {
                return Ok(Some(value));
            }
            match self.legacy.get(service, name)? {
                Some(value) => {
                    self.write_file(dir, service, name, &value)?;
                    let _ = self.legacy.delete(service, name);
                    Ok(Some(value))
                }
                None => Ok(None),
            }
        }

        pub fn write(
            &self,
            dir: &Path,
            service: &str,
            name: &str,
            value: &str,
        ) -> Result<(), CommandError> {
            let _guard = self
                .lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            self.write_file(dir, service, name, value)?;
            let _ = self.legacy.delete(service, name);
            Ok(())
        }

        pub fn delete(&self, dir: &Path, service: &str, name: &str) -> Result<(), CommandError> {
            let _guard = self
                .lock
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let path = Self::secret_path(dir, service, name);
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(failed(error)),
            }
            self.legacy.delete(service, name)
        }
    }

    /// Minimal FIPS 180-4 SHA-256 for fixed-length, case-safe, reserved-name-safe
    /// credential file names without adding a crate dependency.
    pub(super) fn sha256_hex(data: &[u8]) -> String {
        const K: [u32; 64] = [
            0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
            0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
            0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
            0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
            0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
            0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
            0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
            0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
            0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
            0xc67178f2,
        ];
        let mut h: [u32; 8] = [
            0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
            0x5be0cd19,
        ];
        let bit_len = (data.len() as u64).wrapping_mul(8);
        let mut msg = data.to_vec();
        msg.push(0x80);
        while (msg.len() % 64) != 56 {
            msg.push(0);
        }
        msg.extend_from_slice(&bit_len.to_be_bytes());

        for chunk in msg.as_chunks::<64>().0 {
            let mut w = [0u32; 64];
            for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
                w[i] = u32::from_be_bytes(*word);
            }
            for i in 16..64 {
                let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
                let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
                w[i] = w[i - 16]
                    .wrapping_add(s0)
                    .wrapping_add(w[i - 7])
                    .wrapping_add(s1);
            }
            let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
            for i in 0..64 {
                let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
                let ch = (e & f) ^ ((!e) & g);
                let t1 = hh
                    .wrapping_add(s1)
                    .wrapping_add(ch)
                    .wrapping_add(K[i])
                    .wrapping_add(w[i]);
                let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
                let maj = (a & b) ^ (a & c) ^ (b & c);
                let t2 = s0.wrapping_add(maj);
                hh = g;
                g = f;
                f = e;
                e = d.wrapping_add(t1);
                d = c;
                c = b;
                b = a;
                a = t1.wrapping_add(t2);
            }
            for (slot, delta) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
                *slot = slot.wrapping_add(delta);
            }
        }

        let mut out = String::with_capacity(64);
        for word in h {
            use std::fmt::Write;
            let _ = write!(&mut out, "{word:08x}");
        }
        out
    }
}

#[cfg(target_os = "windows")]
mod system {
    use super::dpapi::{DpapiCrypto, DpapiStore, LegacyStore};
    use super::*;
    use keyring::{Entry, Error};
    use std::path::PathBuf;
    use windows::Win32::Foundation::{HLOCAL, LocalFree};
    use windows::Win32::Security::Cryptography::{
        CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
    };
    use windows_core::PCWSTR;

    struct LocalBlobGuard {
        ptr: *mut u8,
        len: usize,
        zero_on_drop: bool,
    }

    impl Drop for LocalBlobGuard {
        fn drop(&mut self) {
            if !self.ptr.is_null() {
                if self.zero_on_drop {
                    for offset in 0..self.len {
                        // SAFETY: `ptr` is valid for `len` bytes allocated by DPAPI until `LocalFree`.
                        unsafe { std::ptr::write_volatile(self.ptr.add(offset), 0) };
                    }
                }
                // SAFETY: `ptr` was allocated by `CryptProtectData` / `CryptUnprotectData` via LocalAlloc.
                unsafe {
                    let _ = LocalFree(Some(HLOCAL(self.ptr.cast())));
                }
            }
        }
    }

    struct WinDpapi;

    impl DpapiCrypto for WinDpapi {
        fn protect(&self, plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, CommandError> {
            let in_blob = CRYPT_INTEGER_BLOB {
                cbData: u32::try_from(plaintext.len())
                    .map_err(|_| failed("secret exceeds DPAPI size limit"))?,
                pbData: plaintext.as_ptr().cast_mut(),
            };
            let entropy_blob = CRYPT_INTEGER_BLOB {
                cbData: u32::try_from(entropy.len())
                    .map_err(|_| failed("entropy exceeds DPAPI size limit"))?,
                pbData: entropy.as_ptr().cast_mut(),
            };
            let mut out_blob = CRYPT_INTEGER_BLOB::default();
            // SAFETY: `in_blob` and `entropy_blob` point to valid immutable buffers for the duration
            // of the call; `out_blob` is populated by Windows and freed via `LocalBlobGuard`.
            unsafe {
                CryptProtectData(
                    &in_blob,
                    PCWSTR::null(),
                    Some(&entropy_blob),
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out_blob,
                )
                .map_err(failed)?;
            }
            let guard = LocalBlobGuard {
                ptr: out_blob.pbData,
                len: out_blob.cbData as usize,
                zero_on_drop: false,
            };
            if guard.len == 0 {
                return Ok(Vec::new());
            }
            if guard.ptr.is_null() {
                return Err(failed("DPAPI returned a null ciphertext buffer"));
            }
            // SAFETY: `guard.ptr` is non-null and valid for `guard.len` bytes until `guard` drops.
            Ok(unsafe { std::slice::from_raw_parts(guard.ptr, guard.len) }.to_vec())
        }

        fn unprotect(&self, ciphertext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, CommandError> {
            let in_blob = CRYPT_INTEGER_BLOB {
                cbData: u32::try_from(ciphertext.len())
                    .map_err(|_| failed("ciphertext exceeds DPAPI size limit"))?,
                pbData: ciphertext.as_ptr().cast_mut(),
            };
            let entropy_blob = CRYPT_INTEGER_BLOB {
                cbData: u32::try_from(entropy.len())
                    .map_err(|_| failed("entropy exceeds DPAPI size limit"))?,
                pbData: entropy.as_ptr().cast_mut(),
            };
            let mut out_blob = CRYPT_INTEGER_BLOB::default();
            // SAFETY: `in_blob` and `entropy_blob` point to valid immutable buffers for the duration
            // of the call; `out_blob` is populated by Windows and freed (after zeroing) via `LocalBlobGuard`.
            unsafe {
                CryptUnprotectData(
                    &in_blob,
                    None,
                    Some(&entropy_blob),
                    None,
                    None,
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out_blob,
                )
                .map_err(failed)?;
            }
            let guard = LocalBlobGuard {
                ptr: out_blob.pbData,
                len: out_blob.cbData as usize,
                zero_on_drop: true,
            };
            if guard.len == 0 {
                return Ok(Vec::new());
            }
            if guard.ptr.is_null() {
                return Err(failed("DPAPI returned a null plaintext buffer"));
            }
            // SAFETY: `guard.ptr` is non-null and valid for `guard.len` bytes until `guard` drops.
            Ok(unsafe { std::slice::from_raw_parts(guard.ptr, guard.len) }.to_vec())
        }
    }

    struct LegacyCredentialManager;

    impl LegacyStore for LegacyCredentialManager {
        fn get(&self, service: &str, name: &str) -> Result<Option<String>, CommandError> {
            match Entry::new(service, name).and_then(|entry| entry.get_password()) {
                Ok(value) => Ok(Some(value)),
                Err(Error::NoEntry) => Ok(None),
                Err(error) => Err(failed(error)),
            }
        }

        fn delete(&self, service: &str, name: &str) -> Result<(), CommandError> {
            match Entry::new(service, name).and_then(|entry| entry.delete_credential()) {
                Ok(()) | Err(Error::NoEntry) => Ok(()),
                Err(error) => Err(failed(error)),
            }
        }
    }

    static STORE: OnceLock<DpapiStore<WinDpapi, LegacyCredentialManager>> = OnceLock::new();

    fn store() -> &'static DpapiStore<WinDpapi, LegacyCredentialManager> {
        STORE.get_or_init(|| DpapiStore::new(WinDpapi, LegacyCredentialManager))
    }

    fn credentials_dir() -> Result<PathBuf, CommandError> {
        crate::storage::data_dir()
            .map(|dir| dir.join("bern-credentials"))
            .ok_or_else(|| failed("application local data folder is unavailable"))
    }

    pub fn read(service: &str, name: &str) -> Result<Option<String>, CommandError> {
        let dir = credentials_dir()?;
        store().read(&dir, service, name)
    }

    pub fn write(service: &str, name: &str, value: &str) -> Result<(), CommandError> {
        let dir = credentials_dir()?;
        store().write(&dir, service, name, value)
    }

    pub fn delete(service: &str, name: &str) -> Result<(), CommandError> {
        let dir = credentials_dir()?;
        store().delete(&dir, service, name)
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::*;
    use keyring::{Entry, Error};

    pub fn read(service: &str, name: &str) -> Result<Option<String>, CommandError> {
        match Entry::new(service, name).and_then(|entry| entry.get_password()) {
            Ok(value) => Ok(Some(value)),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }

    pub fn write(service: &str, name: &str, value: &str) -> Result<(), CommandError> {
        Entry::new(service, name)
            .and_then(|entry| entry.set_password(value))
            .map_err(failed)
    }

    pub fn delete(service: &str, name: &str) -> Result<(), CommandError> {
        match Entry::new(service, name).and_then(|entry| entry.delete_credential()) {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(failed(error)),
        }
    }
}

/// Android's host encrypts credentials with an app-scoped Keystore key.
#[cfg(target_os = "android")]
mod system {
    use super::*;
    pub fn read(_service: &str, name: &str) -> Result<Option<String>, CommandError> {
        crate::platform::request("secret_read", name, "")
            .map(|s| s.strip_prefix("value:").map(str::to_string))
    }
    pub fn write(_service: &str, name: &str, value: &str) -> Result<(), CommandError> {
        crate::platform::request("secret_write", name, value).map(|_| ())
    }
    pub fn delete(_service: &str, name: &str) -> Result<(), CommandError> {
        crate::platform::request("secret_delete", name, "").map(|_| ())
    }
}

#[cfg(not(any(
    target_os = "android",
    target_os = "macos",
    target_os = "ios",
    target_os = "watchos",
    target_os = "windows",
    target_os = "linux"
)))]
mod system {
    use super::*;

    fn unavailable() -> CommandError {
        CommandError::new(
            "secrets_unavailable",
            "this platform has no credential store Bern can use yet",
        )
    }

    pub fn read(_service: &str, _name: &str) -> Result<Option<String>, CommandError> {
        Ok(None)
    }

    pub fn write(_service: &str, _name: &str, _value: &str) -> Result<(), CommandError> {
        Err(unavailable())
    }

    pub fn delete(_service: &str, _name: &str) -> Result<(), CommandError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_without_a_host_keeps_its_secrets_in_memory() {
        assert_eq!(read("token-test").unwrap(), None);
        write("token-test", "abc").unwrap();
        write("token-test", "def").unwrap();
        assert_eq!(read("token-test").unwrap().as_deref(), Some("def"));
        delete("token-test").unwrap();
        delete("token-test").unwrap();
        assert_eq!(read("token-test").unwrap(), None);
        assert_eq!(
            write("../token", "x").unwrap_err().code,
            "invalid_secret_name"
        );
        assert_eq!(
            write(vault::VAULT_ACCOUNT, "x").unwrap_err().code,
            "invalid_secret_name"
        );
    }

    #[derive(Default)]
    struct FakeState {
        items: HashMap<(String, String), Vec<u8>>,
        reads: usize,
        fail_account: Option<String>,
    }

    #[derive(Clone, Default)]
    struct FakeKeychain {
        state: std::sync::Arc<Mutex<FakeState>>,
    }

    impl FakeKeychain {
        fn insert_legacy(&self, service: &str, account: &str, value: &str) {
            self.state
                .lock()
                .unwrap()
                .items
                .insert((service.into(), account.into()), value.as_bytes().to_vec());
        }

        fn reads(&self) -> usize {
            self.state.lock().unwrap().reads
        }

        fn reset_reads(&self) {
            self.state.lock().unwrap().reads = 0;
        }

        fn accounts(&self, service: &str) -> Vec<String> {
            let mut names: Vec<String> = self
                .state
                .lock()
                .unwrap()
                .items
                .keys()
                .filter(|(s, _)| s == service)
                .map(|(_, a)| a.clone())
                .collect();
            names.sort();
            names
        }
    }

    impl vault::KeychainBackend for FakeKeychain {
        fn get(&self, service: &str, account: &str) -> Result<Option<Vec<u8>>, CommandError> {
            let mut state = self.state.lock().unwrap();
            state.reads += 1;
            if state.fail_account.as_deref() == Some(account) {
                return Err(CommandError::new("secrets_failed", "user canceled"));
            }
            Ok(state
                .items
                .get(&(service.to_string(), account.to_string()))
                .cloned())
        }

        fn set(&self, service: &str, account: &str, value: &[u8]) -> Result<(), CommandError> {
            let mut state = self.state.lock().unwrap();
            state
                .items
                .insert((service.to_string(), account.to_string()), value.to_vec());
            Ok(())
        }

        fn delete(&self, service: &str, account: &str) -> Result<(), CommandError> {
            let mut state = self.state.lock().unwrap();
            if state.fail_account.as_deref() == Some(account) {
                return Err(CommandError::new("secrets_failed", "delete failed"));
            }
            state
                .items
                .remove(&(service.to_string(), account.to_string()));
            Ok(())
        }
    }

    #[test]
    fn vault_aggregates_secrets_into_one_keychain_entry_and_migrates_legacy() {
        let backend = FakeKeychain::default();
        let service = "dev.bern.sample";
        for (k, v) in [
            ("account.token", "tok-1"),
            ("cookie.jar", "c=1"),
            ("sync.password", "pw"),
            ("sync.passphrase", "phrase"),
            ("agent.api_key", "sk-1"),
        ] {
            backend.insert_legacy(service, k, v);
        }

        // First process lazily migrates existing entries and remembers absent legacy keys.
        let store1 = vault::VaultStore::new(backend.clone());
        assert_eq!(
            store1.read(service, "account.token").unwrap().as_deref(),
            Some("tok-1")
        );
        assert_eq!(store1.read(service, "legacy.absent").unwrap(), None);
        assert_eq!(
            store1.read(service, "cookie.jar").unwrap().as_deref(),
            Some("c=1")
        );
        assert_eq!(
            store1.read(service, "sync.password").unwrap().as_deref(),
            Some("pw")
        );
        assert_eq!(
            store1.read(service, "sync.passphrase").unwrap().as_deref(),
            Some("phrase")
        );
        assert_eq!(
            store1.read(service, "agent.api_key").unwrap().as_deref(),
            Some("sk-1")
        );
        assert_eq!(backend.accounts(service), vec![vault::VAULT_ACCOUNT]);

        // Simulated restart (fresh in-process cache): reading all 6 keys performs
        // exactly ONE keychain lookup total.
        backend.reset_reads();
        let store2 = vault::VaultStore::new(backend.clone());
        assert_eq!(
            store2.read(service, "account.token").unwrap().as_deref(),
            Some("tok-1")
        );
        assert_eq!(store2.read(service, "legacy.absent").unwrap(), None);
        assert_eq!(
            store2.read(service, "cookie.jar").unwrap().as_deref(),
            Some("c=1")
        );
        assert_eq!(
            store2.read(service, "sync.password").unwrap().as_deref(),
            Some("pw")
        );
        assert_eq!(
            store2.read(service, "sync.passphrase").unwrap().as_deref(),
            Some("phrase")
        );
        assert_eq!(
            store2.read(service, "agent.api_key").unwrap().as_deref(),
            Some("sk-1")
        );
        assert_eq!(backend.reads(), 1);
    }

    #[test]
    fn vault_does_not_create_empty_entry_and_cleans_up_on_last_delete() {
        let backend = FakeKeychain::default();
        let service = "dev.bern.fresh";
        let store = vault::VaultStore::new(backend.clone());
        assert_eq!(store.read(service, "missing").unwrap(), None);
        assert!(backend.accounts(service).is_empty());

        store.write(service, "k1", "v1").unwrap();
        assert_eq!(backend.accounts(service), vec![vault::VAULT_ACCOUNT]);
        assert_eq!(store.read(service, "k1").unwrap().as_deref(), Some("v1"));

        store.delete(service, "k1").unwrap();
        assert!(backend.accounts(service).is_empty());
        assert_eq!(store.read(service, "k1").unwrap(), None);
    }

    #[test]
    fn vault_does_not_cache_denied_legacy_read() {
        let backend = FakeKeychain::default();
        let service = "dev.bern.denied";
        backend.insert_legacy(service, "account.token", "tok-secret");
        backend.state.lock().unwrap().fail_account = Some("account.token".into());

        let store = vault::VaultStore::new(backend.clone());
        assert!(store.read(service, "account.token").is_err());

        backend.state.lock().unwrap().fail_account = None;
        assert_eq!(
            store.read(service, "account.token").unwrap().as_deref(),
            Some("tok-secret")
        );
    }

    #[test]
    fn vault_delete_keeps_state_consistent_on_partial_delete_and_error() {
        let backend = FakeKeychain::default();
        let service = "dev.bern.delete";
        let store = vault::VaultStore::new(backend.clone());
        store.write(service, "k1", "v1").unwrap();
        store.write(service, "k2", "v2").unwrap();

        // Failing legacy delete must leave both the persisted vault and memory cache intact.
        backend.state.lock().unwrap().fail_account = Some("k1".into());
        assert!(store.delete(service, "k1").is_err());
        backend.state.lock().unwrap().fail_account = None;
        assert_eq!(store.read(service, "k1").unwrap().as_deref(), Some("v1"));
        assert_eq!(store.read(service, "k2").unwrap().as_deref(), Some("v2"));

        // Deleting one of multiple keys preserves the remaining key in the single vault entry.
        store.delete(service, "k1").unwrap();
        assert_eq!(store.read(service, "k1").unwrap(), None);
        assert_eq!(store.read(service, "k2").unwrap().as_deref(), Some("v2"));
        assert_eq!(backend.accounts(service), vec![vault::VAULT_ACCOUNT]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    mod dpapi_tests {
        use super::*;
        use std::path::PathBuf;
        use std::sync::atomic::{AtomicU64, Ordering};

        static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

        struct TempDir(PathBuf);

        impl TempDir {
            fn new(label: &str) -> Self {
                let id = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
                let path = std::env::temp_dir().join(format!(
                    "bern-dpapi-test-{label}-{}-{id}",
                    std::process::id()
                ));
                let _ = std::fs::remove_dir_all(&path);
                std::fs::create_dir_all(&path).unwrap();
                Self(path)
            }
        }

        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        #[derive(Default)]
        struct FakeDpapi {
            fail_protect: bool,
        }

        impl dpapi::DpapiCrypto for FakeDpapi {
            fn protect(&self, plaintext: &[u8], entropy: &[u8]) -> Result<Vec<u8>, CommandError> {
                if self.fail_protect {
                    return Err(CommandError::new("secrets_failed", "protect failed"));
                }
                let tag = dpapi::sha256_hex(entropy);
                let mut out = Vec::with_capacity(tag.len() + plaintext.len());
                out.extend_from_slice(tag.as_bytes());
                for (i, &b) in plaintext.iter().enumerate() {
                    out.push(b ^ entropy[i % entropy.len()]);
                }
                Ok(out)
            }

            fn unprotect(
                &self,
                ciphertext: &[u8],
                entropy: &[u8],
            ) -> Result<Vec<u8>, CommandError> {
                let expected = dpapi::sha256_hex(entropy);
                if ciphertext.len() < expected.len()
                    || &ciphertext[..expected.len()] != expected.as_bytes()
                {
                    return Err(CommandError::new("secrets_failed", "entropy mismatch"));
                }
                let body = &ciphertext[expected.len()..];
                Ok(body
                    .iter()
                    .enumerate()
                    .map(|(i, &b)| b ^ entropy[i % entropy.len()])
                    .collect())
            }
        }

        #[derive(Default)]
        struct FakeLegacyState {
            items: HashMap<(String, String), String>,
            reads: usize,
            fail_delete: Option<String>,
        }

        #[derive(Clone, Default)]
        struct FakeLegacy {
            state: std::sync::Arc<Mutex<FakeLegacyState>>,
        }

        impl FakeLegacy {
            fn insert(&self, service: &str, name: &str, value: &str) {
                self.state
                    .lock()
                    .unwrap()
                    .items
                    .insert((service.into(), name.into()), value.into());
            }

            fn reads(&self) -> usize {
                self.state.lock().unwrap().reads
            }

            fn has(&self, service: &str, name: &str) -> bool {
                self.state
                    .lock()
                    .unwrap()
                    .items
                    .contains_key(&(service.into(), name.into()))
            }
        }

        impl dpapi::LegacyStore for FakeLegacy {
            fn get(&self, service: &str, name: &str) -> Result<Option<String>, CommandError> {
                let mut state = self.state.lock().unwrap();
                state.reads += 1;
                Ok(state.items.get(&(service.into(), name.into())).cloned())
            }

            fn delete(&self, service: &str, name: &str) -> Result<(), CommandError> {
                let mut state = self.state.lock().unwrap();
                if state.fail_delete.as_deref() == Some(name) {
                    return Err(CommandError::new("secrets_failed", "legacy delete failed"));
                }
                state.items.remove(&(service.into(), name.into()));
                Ok(())
            }
        }

        #[test]
        fn sha256_matches_standard_vectors() {
            assert_eq!(
                dpapi::sha256_hex(b""),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            );
            assert_eq!(
                dpapi::sha256_hex(b"abc"),
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
            );
        }

        #[test]
        fn dpapi_stores_large_empty_case_sensitive_and_reserved_names() {
            let dir = TempDir::new("large");
            let legacy = FakeLegacy::default();
            let store = dpapi::DpapiStore::new(FakeDpapi::default(), legacy);
            let service = "dev.bern.sample";

            // Well above Windows Credential Manager's 2560-byte blob limit.
            let large_payload = "cookie=value;".repeat(1500);
            assert!(large_payload.len() > 16_000);
            store
                .write(&dir.0, service, "session.cookies", &large_payload)
                .unwrap();
            assert_eq!(
                store
                    .read(&dir.0, service, "session.cookies")
                    .unwrap()
                    .as_deref(),
                Some(large_payload.as_str())
            );

            // Empty secret values round-trip cleanly.
            store.write(&dir.0, service, "empty.value", "").unwrap();
            assert_eq!(
                store
                    .read(&dir.0, service, "empty.value")
                    .unwrap()
                    .as_deref(),
                Some("")
            );

            // Case-distinct keys and Windows reserved device names do not collide.
            store.write(&dir.0, service, "Token", "upper").unwrap();
            store.write(&dir.0, service, "token", "lower").unwrap();
            store.write(&dir.0, service, "CON", "reserved-con").unwrap();
            store.write(&dir.0, service, "NUL", "reserved-nul").unwrap();
            assert_eq!(
                store.read(&dir.0, service, "Token").unwrap().as_deref(),
                Some("upper")
            );
            assert_eq!(
                store.read(&dir.0, service, "token").unwrap().as_deref(),
                Some("lower")
            );
            assert_eq!(
                store.read(&dir.0, service, "CON").unwrap().as_deref(),
                Some("reserved-con")
            );
            assert_eq!(
                store.read(&dir.0, service, "NUL").unwrap().as_deref(),
                Some("reserved-nul")
            );
        }

        #[test]
        fn dpapi_migrates_legacy_entries_and_avoids_resurrection() {
            let dir = TempDir::new("migrate");
            let legacy = FakeLegacy::default();
            let service = "dev.bern.migrate";
            legacy.insert(service, "account.token", "legacy-secret");
            legacy.insert(service, "overwritten.token", "old-secret");
            legacy.insert(service, "deleted.token", "bye-secret");

            let store = dpapi::DpapiStore::new(FakeDpapi::default(), legacy.clone());

            // First read migrates from legacy store and deletes the old entry.
            assert_eq!(
                store
                    .read(&dir.0, service, "account.token")
                    .unwrap()
                    .as_deref(),
                Some("legacy-secret")
            );
            assert!(!legacy.has(service, "account.token"));
            assert_eq!(legacy.reads(), 1);

            // Subsequent reads hit the DPAPI file directly without touching legacy storage.
            assert_eq!(
                store
                    .read(&dir.0, service, "account.token")
                    .unwrap()
                    .as_deref(),
                Some("legacy-secret")
            );
            assert_eq!(legacy.reads(), 1);

            // Writing a new value cleans up the legacy entry so a later delete cannot resurrect it.
            store
                .write(&dir.0, service, "overwritten.token", "new-secret")
                .unwrap();
            assert!(!legacy.has(service, "overwritten.token"));
            store.delete(&dir.0, service, "overwritten.token").unwrap();
            assert_eq!(
                store.read(&dir.0, service, "overwritten.token").unwrap(),
                None
            );

            // Delete propagates legacy delete failures instead of silently leaving a legacy copy.
            legacy.state.lock().unwrap().fail_delete = Some("deleted.token".into());
            assert!(store.delete(&dir.0, service, "deleted.token").is_err());
            legacy.state.lock().unwrap().fail_delete = None;
            store.delete(&dir.0, service, "deleted.token").unwrap();
            assert!(!legacy.has(service, "deleted.token"));
            assert_eq!(store.read(&dir.0, service, "deleted.token").unwrap(), None);
        }

        #[test]
        fn dpapi_rejects_swapped_or_corrupt_files_and_preserves_legacy_on_write_error() {
            let dir = TempDir::new("integrity");
            let legacy = FakeLegacy::default();
            let service = "dev.bern.integrity";
            legacy.insert(service, "k.fail", "keep-me");

            let failing = dpapi::DpapiStore::new(FakeDpapi { fail_protect: true }, legacy.clone());
            assert!(failing.read(&dir.0, service, "k.fail").is_err());
            assert!(legacy.has(service, "k.fail"));

            let store = dpapi::DpapiStore::new(FakeDpapi::default(), legacy);
            store.write(&dir.0, service, "key.a", "alpha").unwrap();
            store.write(&dir.0, service, "key.b", "beta").unwrap();

            // Swapping ciphertext files across keys fails entropy binding check.
            let files: Vec<PathBuf> = std::fs::read_dir(&dir.0)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            assert_eq!(files.len(), 2);
            let bytes0 = std::fs::read(&files[0]).unwrap();
            std::fs::write(&files[1], &bytes0).unwrap();
            let swapped_err = store.read(&dir.0, service, "key.a").is_err()
                || store.read(&dir.0, service, "key.b").is_err();
            assert!(swapped_err);

            // Corrupt header fails explicitly instead of returning None.
            std::fs::write(&files[0], b"corrupt").unwrap();
            assert!(
                store.read(&dir.0, service, "key.a").is_err()
                    || store.read(&dir.0, service, "key.b").is_err()
            );
        }
    }
}
