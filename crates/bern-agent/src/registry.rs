use super::*;
use bern_command::storage::Store;
pub trait SnapshotStore: Send + Sync {
    #[cfg(target_arch = "wasm32")]
    fn needs_browser_lock(&self) -> bool {
        false
    }
    fn read(&self) -> Result<Option<Vec<u8>>>;
    /// Replace the complete snapshot only if the previous bytes still match.
    fn replace(&self, previous: Option<&[u8]>, next: &[u8]) -> Result<()>;
}
pub(crate) fn conflict(kind: &str) -> Error {
    Error::new(
        if kind == "plugins" {
            "plugin_conflict"
        } else {
            "skill_conflict"
        },
        "The saved registry changed; reload and retry",
    )
}
pub(crate) struct PrivateStore {
    key: String,
    kind: &'static str,
    store: Store,
    #[cfg(not(target_arch = "wasm32"))]
    directory: std::path::PathBuf,
}
impl PrivateStore {
    pub(crate) fn application(kind: &'static str) -> Result<Self> {
        if kind == "skills" && bern_command::storage::application_id().is_none() {
            return Err(Error::new(
                "storage_unavailable",
                "Application storage is not installed",
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        let directory = bern_command::storage::data_dir()
            .ok_or_else(|| {
                Error::new(
                    if kind == "plugins" {
                        "invalid_plugin"
                    } else {
                        "storage_unavailable"
                    },
                    "Application data directory unavailable",
                )
            })?
            .join("agent")
            .join(kind);
        Ok(Self {
            key: format!("agent.{kind}"),
            kind,
            #[cfg(not(target_arch = "wasm32"))]
            store: Store::directory(&directory),
            #[cfg(not(target_arch = "wasm32"))]
            directory,
            #[cfg(target_arch = "wasm32")]
            store: Store::host(),
        })
    }
}
impl SnapshotStore for PrivateStore {
    #[cfg(target_arch = "wasm32")]
    fn needs_browser_lock(&self) -> bool {
        true
    }
    fn read(&self) -> Result<Option<Vec<u8>>> {
        Ok(self.store.read(&self.key)?)
    }
    fn replace(&self, previous: Option<&[u8]>, next: &[u8]) -> Result<()> {
        #[cfg(not(target_arch = "wasm32"))]
        let _lock = {
            let storage_error =
                |e: std::io::Error| Error::new(storage_code(self.kind), e.to_string());
            std::fs::create_dir_all(&self.directory).map_err(storage_error)?;
            let lock = std::fs::File::options()
                .write(true)
                .create(true)
                .truncate(false)
                .open(self.directory.join(".lock"))
                .map_err(storage_error)?;
            lock.lock().map_err(storage_error)?;
            lock
        };
        if self.read()?.as_deref() != previous {
            return Err(conflict(self.kind));
        }
        Ok(self.store.write(&self.key, next)?)
    }
}
fn storage_code(kind: &str) -> &'static str {
    if kind == "plugins" {
        "plugin_storage"
    } else {
        "skill_storage"
    }
}
#[cfg(target_arch = "wasm32")]
pub(crate) mod web_lock {
    use super::*;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;
    #[wasm_bindgen(inline_js = "
        export function pluginLease(name){
            const abort=new AbortController();
            let release, enter;
            const entered=new Promise(resolve=>{enter=resolve});
            const wait=new Promise(resolve=>{release=resolve});
            const work=navigator.locks.request(name,{signal:abort.signal},async()=>{enter();await wait});
            return {ready:Promise.race([entered,work]),close:()=>{abort.abort();release();}};
        }
    ")]
    extern "C" {
        #[wasm_bindgen(catch,js_name=pluginLease)]
        fn lease(name: &str) -> std::result::Result<Lease, JsValue>;
        type Lease;
        #[wasm_bindgen(method, getter)]
        fn ready(this: &Lease) -> js_sys::Promise;
        #[wasm_bindgen(method)]
        fn close(this: &Lease);
    }
    pub(crate) struct Guard(Lease);
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.close()
        }
    }
    pub(crate) async fn acquire(kind: &str) -> Result<Guard> {
        let name = format!(
            "bern:{kind}:{}",
            bern_command::storage::application_id().unwrap_or_default()
        );
        let failure = |_| {
            Error::new(
                storage_code(kind),
                "Could not obtain the browser storage lock",
            )
        };
        let guard = Guard(lease(&name).map_err(failure)?);
        JsFuture::from(guard.0.ready()).await.map_err(failure)?;
        Ok(guard)
    }
}
