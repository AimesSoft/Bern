use super::*;
use bern_command::{secrets, storage::Store};

use std::sync::{Mutex, OnceLock};

pub use bern_protocol::agent::AgentConfig as Config;
#[derive(Clone, Serialize, Deserialize)]
pub struct SettingsView {
    #[serde(default)]
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
    #[serde(default)]
    pub cli_command: String,
    #[serde(default)]
    pub cli_supported: bool,
    pub has_key: bool,
    pub persistent_secrets: bool,
}
#[derive(Default)]
pub enum KeyChange {
    #[default]
    Keep,
    Replace(String),
    Clear,
}
#[derive(Default)]
pub struct Draft {
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
    pub cli_command: String,
    pub key: KeyChange,
}
#[derive(Clone)]
pub struct Account {
    pub provider: Provider,
    pub base_url: String,
    pub model: String,
    pub cli_command: String,
    pub api_key: Option<String>,
}
impl Account {
    pub(crate) fn session_scope(&self) -> String {
        match self.provider {
            Provider::Api => self.base_url.clone(),
            Provider::CustomCli => format!("cli:custom:{}", self.cli_command.trim()),
            other => format!("cli:{}", other.as_str()),
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
struct Profile {
    #[serde(default)]
    provider: Provider,
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    model: String,
    #[serde(default)]
    cli_command: String,
    key: Option<String>,
    revision: u64,
}
/// The profile contains only public settings and a credential reference.
pub trait SettingsStore: Send + Sync {
    /// Hold the store's writer lock until the credential and profile update completes.
    fn begin_edit(&self) -> Result<Option<Box<dyn Send>>> {
        Ok(None)
    }
    fn read_profile(&self) -> Result<Option<Vec<u8>>>;
    fn write_profile(&self, bytes: &[u8]) -> Result<()>;
    fn read_secret(&self, name: &str) -> Result<Option<String>>;
    fn write_secret(&self, name: &str, value: &str) -> Result<()>;
    fn delete_secret(&self, name: &str) -> Result<()>;
    fn persistent_secrets(&self) -> bool;
}
#[derive(Default)]
pub struct ApplicationStore {
    session: Mutex<std::collections::BTreeMap<String, String>>,
}
impl SettingsStore for ApplicationStore {
    #[cfg(not(target_arch = "wasm32"))]
    fn begin_edit(&self) -> Result<Option<Box<dyn Send>>> {
        let dir = bern_command::storage::data_dir().ok_or_else(|| {
            Error::new("storage_unavailable", "Private data directory unavailable")
        })?;
        let lock = std::fs::File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("agent.settings.lock"))
            .map_err(|e| Error::new("settings_lock", e.to_string()))?;
        lock.lock()
            .map_err(|e| Error::new("settings_lock", e.to_string()))?;
        Ok(Some(Box::new(lock)))
    }
    fn read_profile(&self) -> Result<Option<Vec<u8>>> {
        Ok(Store::host().read("agent.settings")?)
    }
    fn write_profile(&self, bytes: &[u8]) -> Result<()> {
        if bern_command::storage::application_id().is_none() {
            return Err(Error::new(
                "storage_unavailable",
                "Application storage is not installed",
            ));
        }
        Ok(Store::host().write("agent.settings", bytes)?)
    }
    fn persistent_secrets(&self) -> bool {
        cfg!(any(
            target_os = "macos",
            target_os = "ios",
            target_os = "watchos",
            target_os = "linux",
            target_os = "android",
            target_os = "windows"
        ))
    }
    fn read_secret(&self, name: &str) -> Result<Option<String>> {
        if self.persistent_secrets() {
            Ok(secrets::read(name)?)
        } else {
            Ok(self.session.lock().unwrap().get(name).cloned())
        }
    }
    fn write_secret(&self, name: &str, value: &str) -> Result<()> {
        if self.persistent_secrets() {
            secrets::write(name, value)?
        } else {
            self.session
                .lock()
                .unwrap()
                .insert(name.into(), value.into());
        }
        Ok(())
    }
    fn delete_secret(&self, name: &str) -> Result<()> {
        if self.persistent_secrets() {
            secrets::delete(name)?
        } else {
            self.session.lock().unwrap().remove(name);
        }
        Ok(())
    }
}
pub struct Settings {
    pub(crate) config: Config,
    pub(crate) application: ApplicationSkills,
    store: Arc<dyn SettingsStore>,
    lock: Mutex<()>,
}
fn application_settings_slot() -> &'static Mutex<Arc<Settings>> {
    static SETTINGS: OnceLock<Mutex<Arc<Settings>>> = OnceLock::new();
    SETTINGS.get_or_init(|| {
        Mutex::new(Arc::new(Settings::new(
            Config::default(),
            Arc::new(ApplicationStore::default()),
        )))
    })
}

/// Access the app's API settings during engine construction or from a UI event.
pub fn settings() -> Arc<Settings> {
    application_settings_slot().lock().unwrap().clone()
}

/// Called by the generated engine factory after private storage is installed.
#[doc(hidden)]
pub fn configure(config: Config) {
    configure_application(config, ApplicationSkills::default());
}

/// Install one immutable skill set with its matching host settings.
#[doc(hidden)]
pub fn configure_application(config: Config, application: ApplicationSkills) {
    let mut slot = application_settings_slot().lock().unwrap();
    if slot.config != config || slot.application != application {
        let mut settings = Settings::new(config, slot.store.clone());
        settings.application = application;
        *slot = Arc::new(settings);
    }
}

fn endpoint(value: &str) -> Result<String> {
    bern_protocol::agent::endpoint(value).map_err(|message| Error::new("invalid_endpoint", message))
}

// A browser profile is shared across tabs, while a credential is local to its
// tab. Concurrent saves must never alias credentials for different endpoints.
#[cfg(target_arch = "wasm32")]
fn credential_id(prefix: &str, _revision: u64) -> Result<String> {
    let mut nonce = [0u8; 16];
    let crypto = web_sys::window()
        .and_then(|w| w.crypto().ok())
        .ok_or_else(|| Error::new("settings_key", "Browser cryptography unavailable"))?;
    crypto
        .get_random_values_with_u8_array(&mut nonce)
        .map_err(|_| Error::new("settings_key", "Could not allocate a session credential"))?;
    Ok(format!("{prefix}.{:032x}", u128::from_le_bytes(nonce)))
}
#[cfg(not(target_arch = "wasm32"))]
fn credential_id(prefix: &str, revision: u64) -> Result<String> {
    Ok(format!("{prefix}.{revision}"))
}
impl Settings {
    pub fn new(config: Config, store: Arc<dyn SettingsStore>) -> Self {
        Self {
            config,
            application: ApplicationSkills::default(),
            store,
            lock: Mutex::new(()),
        }
    }
    fn profile(&self) -> Result<Profile> {
        if let Some(bytes) = self.store.read_profile()? {
            return serde_json::from_slice(&bytes)
                .map_err(|_| Error::new("invalid_settings", "Cannot read saved API settings"));
        }
        Ok(Profile {
            provider: Provider::Api,
            base_url: endpoint(&self.config.base_url)?,
            model: self.config.model.clone(),
            cli_command: String::new(),
            key: Some(self.config.api_key_secret.clone()),
            revision: 0,
        })
    }
    fn account_for(&self, p: &Profile) -> Result<Account> {
        let base_url = if p.base_url.trim().is_empty() {
            endpoint(&self.config.base_url)?
        } else {
            endpoint(&p.base_url)?
        };
        Ok(Account {
            provider: p.provider,
            base_url,
            model: p.model.clone(),
            cli_command: p.cli_command.clone(),
            api_key: p
                .key
                .as_ref()
                .map(|name| self.store.read_secret(name))
                .transpose()?
                .flatten(),
        })
    }
    pub fn load(&self) -> Result<SettingsView> {
        let _lock = self.lock.lock().unwrap();
        let a = self.account_for(&self.profile()?)?;
        Ok(SettingsView {
            provider: a.provider,
            base_url: a.base_url,
            model: a.model,
            cli_command: a.cli_command,
            cli_supported: Provider::cli_supported(),
            has_key: a.api_key.is_some(),
            persistent_secrets: self.store.persistent_secrets(),
        })
    }
    pub(crate) fn account(&self) -> Result<Account> {
        let _lock = self.lock.lock().unwrap();
        self.account_for(&self.profile()?)
    }
    fn draft_account(&self, old: &Profile, draft: &Draft) -> Result<Account> {
        let cli_command = draft.cli_command.trim().to_owned();
        if draft.provider.is_cli() {
            cli::validate_cli(draft.provider, &cli_command)?;
            let old_base = if old.base_url.trim().is_empty() {
                endpoint(&self.config.base_url)?
            } else {
                endpoint(&old.base_url)?
            };
            let base_url = if draft.base_url.trim().is_empty() {
                old_base
            } else {
                endpoint(&draft.base_url).unwrap_or(old_base)
            };
            let api_key = match &draft.key {
                KeyChange::Clear => None,
                KeyChange::Keep => self.account_for(old)?.api_key,
                KeyChange::Replace(k)
                    if !k.trim().is_empty() && !k.chars().any(char::is_control) =>
                {
                    Some(k.trim().into())
                }
                KeyChange::Replace(_) => self.account_for(old)?.api_key,
            };
            return Ok(Account {
                provider: draft.provider,
                base_url,
                model: draft.model.trim().to_owned(),
                cli_command,
                api_key,
            });
        }
        let base_url = endpoint(&draft.base_url)?;
        let model = draft.model.trim().to_owned();
        if model.is_empty() {
            return Err(Error::new("invalid_model", "Enter a model name"));
        }
        let old_base = if old.base_url.trim().is_empty() {
            endpoint(&self.config.base_url)?
        } else {
            endpoint(&old.base_url)?
        };
        let key = match &draft.key {
            KeyChange::Keep if base_url == old_base => self.account_for(old)?.api_key,
            KeyChange::Keep => {
                return Err(Error::new(
                    "key_choice_required",
                    "Choose a key for this endpoint or explicitly clear it",
                ));
            }
            KeyChange::Replace(k) if !k.trim().is_empty() && !k.chars().any(char::is_control) => {
                Some(k.trim().into())
            }
            KeyChange::Replace(_) => {
                return Err(Error::new(
                    "invalid_key",
                    "Enter a valid credential or clear the field",
                ));
            }
            KeyChange::Clear => None,
        };
        Ok(Account {
            provider: Provider::Api,
            base_url,
            model,
            cli_command: if cli_command.is_empty() {
                old.cli_command.clone()
            } else {
                cli_command
            },
            api_key: key,
        })
    }
    /// Start a draft connection test from a synchronous UI event handler.
    pub fn test_draft(
        self: &Arc<Self>,
        draft: Draft,
        done: impl FnOnce(Result<()>) + Send + 'static,
    ) -> Cancel {
        let settings = self.clone();
        let cancel = Cancel::new();
        let task = cancel.clone();
        spawn(move || async move { done(settings.test_cancellable(&draft, task).await) });
        cancel
    }
    pub async fn test(&self, draft: &Draft) -> Result<()> {
        self.test_cancellable(draft, Cancel::new()).await
    }
    async fn test_cancellable(&self, draft: &Draft, cancel: Cancel) -> Result<()> {
        cancel.check()?;
        let account = {
            let _lock = self.lock.lock().unwrap();
            self.draft_account(&self.profile()?, draft)?
        };
        if account.provider.is_cli() {
            let result = cli::test_cli(&account, &cancel, self.config.step_timeout_ms).await;
            cancel.cancel();
            return result;
        }
        let request = serde_json::json!({"model":account.model,"messages":[{"role":"user","content":"Reply OK"}],"stream":true});
        let call = OpenAiCompatible.complete(account, request, cancel.clone(), Arc::new(|_| {}));
        let result = bounded(call, &cancel, self.config.step_timeout_ms).await;
        cancel.cancel();
        result.map(|_| ())
    }
    pub fn save(&self, draft: &Draft) -> Result<()> {
        let _lock = self.lock.lock().unwrap();
        let _writer = self.store.begin_edit()?;
        let old = self.profile()?;
        let account = self.draft_account(&old, draft)?;
        let revision = old
            .revision
            .checked_add(1)
            .ok_or_else(|| Error::new("invalid_settings", "Settings revision overflow"))?;
        let key = match &draft.key {
            KeyChange::Keep => old.key.clone(),
            KeyChange::Clear => None,
            KeyChange::Replace(_) => Some(credential_id(&self.config.api_key_secret, revision)?),
        };
        let bytes = serde_json::to_vec(&Profile {
            provider: account.provider,
            base_url: account.base_url,
            model: account.model,
            cli_command: account.cli_command,
            key: key.clone(),
            revision,
        })
        .map_err(|e| Error::new("invalid_settings", e.to_string()))?;
        let replaced = matches!(draft.key, KeyChange::Replace(_));
        if replaced && let (Some(name), Some(value)) = (&key, &account.api_key) {
            self.store.write_secret(name, value)?
        }
        if let Err(error) = self.store.write_profile(&bytes) {
            if replaced && let Some(name) = &key {
                let _ = self.store.delete_secret(name);
            }
            return Err(error);
        }
        if old.key != key
            && let Some(name) = old.key
            && name != self.config.api_key_secret
        {
            self.store.delete_secret(&name)?
        }
        Ok(())
    }
}
