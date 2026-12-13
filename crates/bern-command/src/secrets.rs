//! Secrets the application keeps for the user, such as a sign-in token, in
//! the system's credential store: the Keychain on macOS and iOS, the
//! Credential Manager on Windows, the Secret Service on Linux. They stay out
//! of the application's files, so copying or syncing those never carries a
//! secret along.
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

#[cfg(any(target_os = "windows", target_os = "linux"))]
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
}
