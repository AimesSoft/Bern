use super::*;
use crate::run::{ToolContext, schema};
use bern_command::storage::Store;
use bern_protocol::cli::{CliDispatcher, CliError};
use bern_script::sandbox::Sandbox;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Mutex};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub description: String,
    pub parameters: Value,
}
#[derive(Clone, Serialize, Deserialize)]
struct Plugin {
    manifest: Manifest,
    source: String,
    enabled: bool,
    version: u64,
}
#[derive(Default, Clone, Serialize, Deserialize)]
struct Snapshot {
    revision: u64,
    plugins: BTreeMap<String, Plugin>,
}
pub trait PluginStore: Send + Sync {
    #[cfg(target_arch = "wasm32")]
    fn needs_browser_lock(&self) -> bool {
        false
    }
    fn read(&self) -> Result<Option<Vec<u8>>>;
    /// Replace the complete snapshot only if the previous bytes still match.
    fn replace(&self, previous: Option<&[u8]>, next: &[u8]) -> Result<()>;
}
fn conflict() -> Error {
    Error::new(
        "plugin_conflict",
        "Plugin registry changed; list plugins and retry",
    )
}
struct PrivateStore {
    store: Store,
    #[cfg(not(target_arch = "wasm32"))]
    directory: std::path::PathBuf,
}
impl PluginStore for PrivateStore {
    #[cfg(target_arch = "wasm32")]
    fn needs_browser_lock(&self) -> bool {
        true
    }
    fn read(&self) -> Result<Option<Vec<u8>>> {
        Ok(self.store.read("agent.plugins")?)
    }
    fn replace(&self, previous: Option<&[u8]>, next: &[u8]) -> Result<()> {
        #[cfg(not(target_arch = "wasm32"))]
        let _lock = {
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
            return Err(conflict());
        }
        Ok(self.store.write("agent.plugins", next)?)
    }
}
#[cfg(not(target_arch = "wasm32"))]
fn storage_error(e: std::io::Error) -> Error {
    Error::new("plugin_storage", e.to_string())
}
struct Registry {
    snapshot: Snapshot,
    bytes: Option<Vec<u8>>,
    ready: BTreeMap<String, Prepared>,
}
pub struct Plugins {
    store: Arc<dyn PluginStore>,
    registry: Mutex<Registry>,
}
struct Bridge(Mutex<Option<ToolContext>>);
impl CliDispatcher for Bridge {
    fn dispatch(
        &self,
        input: CliInput,
        _: Arc<CliPolicy>,
        done: Box<dyn FnOnce(std::result::Result<Value, CliError>) + Send>,
    ) {
        let tool = self.0.lock().unwrap().clone();
        let Some(tool) = tool else {
            return done(Err(CliError::permission_denied(
                "Plugin initialization has no command access",
            )));
        };
        spawn(move || async move {
            let r = bounded(
                tool.command(input),
                &tool.scope,
                tool.agent.config.step_timeout_ms,
            )
            .await;
            done(r.map_err(|e| CliError::new(e.code, e.message)))
        });
    }
}
struct Prepared {
    vm: Sandbox,
    bridge: Arc<Bridge>,
}
impl Prepared {
    fn new() -> Result<Self> {
        let bridge = Arc::new(Bridge(Mutex::new(None)));
        let vm = Sandbox::new(bridge.clone()).map_err(js_error)?;
        Ok(Self { vm, bridge })
    }
    async fn module(source: &str) -> Result<Self> {
        let p = Self::new()?;
        p.vm.evaluate(source.into(), true).await.map_err(js_error)?;
        Ok(p)
    }
    async fn eval(self, tool: &ToolContext, source: String) -> Result<Value> {
        *self.bridge.0.lock().unwrap() = Some(tool.clone());
        let result = self.vm.evaluate(source, false).await.map_err(js_error);
        self.bridge.0.lock().unwrap().take();
        result
    }
}
fn js_error(e: bern_script::Error) -> Error {
    Error::new("javascript_error", e.0)
}
fn invalid(s: &str) -> Error {
    Error::new("invalid_plugin", s)
}
fn field<'a>(args: &'a Value, key: &str) -> Result<&'a str> {
    args[key].as_str().ok_or_else(|| invalid(key))
}
fn check_manifest(m: &Manifest) -> Result<()> {
    if m.id.is_empty()
        || m.id.len() > 64
        || !m
            .id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
        || m.name.trim().is_empty()
        || m.name.len() > 128
        || m.description.len() > 1024
        || m.parameters.to_string().len() > 8192
        || m.parameters["type"] != "object"
    {
        return Err(invalid("Invalid id, name, description or parameter schema"));
    }
    check_schema(&m.parameters, None, 0)
}
fn check_schema(schema: &Value, value: Option<&Value>, depth: usize) -> Result<()> {
    let mismatch = || invalid("Value or parameter schema does not match the declared JSON types");
    let obj = schema.as_object().ok_or_else(mismatch)?;
    if depth > 8
        || obj.keys().any(|k| {
            !matches!(
                k.as_str(),
                "type"
                    | "description"
                    | "properties"
                    | "required"
                    | "items"
                    | "enum"
                    | "additionalProperties"
            )
        })
    {
        return Err(mismatch());
    }
    let ty = schema["type"].as_str().ok_or_else(mismatch)?;
    if !matches!(
        ty,
        "object" | "array" | "integer" | "number" | "string" | "boolean" | "null"
    ) {
        return Err(mismatch());
    }
    if let Some(v) = value {
        let ok = match ty {
            "object" => v.is_object(),
            "array" => v.is_array(),
            "integer" => v.is_i64() || v.is_u64(),
            "number" => v.is_number(),
            "string" => v.is_string(),
            "boolean" => v.is_boolean(),
            _ => v.is_null(),
        };
        if !ok {
            return Err(mismatch());
        }
    }
    if let Some(e) = obj.get("enum") {
        let vs = e.as_array().ok_or_else(mismatch)?;
        if vs.is_empty() || value.is_some_and(|v| !vs.contains(v)) {
            return Err(mismatch());
        }
    }
    if let Some(props) = obj.get("properties") {
        for (k, child) in props.as_object().ok_or_else(mismatch)? {
            check_schema(child, value.and_then(|v| v.get(k)), depth + 1)?
        }
    }
    if let Some(req) = obj.get("required") {
        for k in req.as_array().ok_or_else(mismatch)? {
            let k = k.as_str().ok_or_else(mismatch)?;
            if schema["properties"].get(k).is_none() || value.is_some_and(|v| v.get(k).is_none()) {
                return Err(mismatch());
            }
        }
    }
    if let Some(extra) = obj.get("additionalProperties")
        && !extra.as_bool().ok_or_else(mismatch)?
        && value
            .and_then(Value::as_object)
            .is_some_and(|o| o.keys().any(|k| schema["properties"].get(k).is_none()))
    {
        return Err(mismatch());
    }
    if let Some(items) = obj.get("items") {
        check_schema(items, None, depth + 1)?;
        if let Some(vs) = value.and_then(Value::as_array) {
            for v in vs {
                check_schema(items, Some(v), depth + 1)?
            }
        }
    }
    Ok(())
}
impl Plugins {
    pub fn application() -> Result<Self> {
        #[cfg(not(target_arch = "wasm32"))]
        let store = {
            let directory = bern_command::storage::data_dir()
                .ok_or_else(|| invalid("Application data directory unavailable"))?
                .join("agent")
                .join("plugins");
            PrivateStore {
                store: Store::directory(&directory),
                directory,
            }
        };
        #[cfg(target_arch = "wasm32")]
        let store = PrivateStore {
            store: Store::host(),
        };
        Self::open(Arc::new(store))
    }
    pub fn open(store: Arc<dyn PluginStore>) -> Result<Self> {
        let bytes = store.read()?;
        let snapshot = Self::decode(bytes.as_deref())?;
        Ok(Self {
            store,
            registry: Mutex::new(Registry {
                snapshot,
                bytes,
                ready: BTreeMap::new(),
            }),
        })
    }
    fn decode(bytes: Option<&[u8]>) -> Result<Snapshot> {
        let snapshot: Snapshot = match bytes {
            Some(b) => {
                serde_json::from_slice(b).map_err(|_| invalid("Invalid saved plugin registry"))?
            }
            None => Default::default(),
        };
        for (id, p) in &snapshot.plugins {
            check_manifest(&p.manifest)?;
            if *id != p.manifest.id {
                return Err(invalid("Invalid stored plugin identity"));
            }
        }
        Ok(snapshot)
    }
    /// Observe a durable update made by another application window or instance.
    pub(crate) fn refresh(&self) -> Result<()> {
        let mut registry = self.registry.lock().unwrap();
        let bytes = self.store.read()?;
        if registry.bytes != bytes {
            registry.snapshot = Self::decode(bytes.as_deref())?;
            registry.bytes = bytes;
            registry.ready.clear()
        }
        Ok(())
    }
    /// Verify enabled modules after restart before advertising them to the model.
    pub(crate) async fn restore(&self) -> Result<()> {
        self.refresh()?;
        let missing = {
            let registry = self.registry.lock().unwrap();
            registry
                .snapshot
                .plugins
                .values()
                .filter(|p| p.enabled && !registry.ready.contains_key(&p.manifest.id))
                .cloned()
                .collect::<Vec<_>>()
        };
        for plugin in missing {
            let prepared = Prepared::module(&plugin.source).await?;
            let id = &plugin.manifest.id;
            let mut registry = self.registry.lock().unwrap();
            if registry
                .snapshot
                .plugins
                .get(id)
                .is_some_and(|p| p.enabled && p.version == plugin.version)
            {
                registry.ready.entry(id.clone()).or_insert(prepared);
            }
        }
        Ok(())
    }
    pub(crate) fn enabled(&self) -> Value {
        let r = self.registry.lock().unwrap();
        json!(
            r.snapshot
                .plugins
                .values()
                .filter(|p| p.enabled)
                .map(|p| &p.manifest)
                .collect::<Vec<_>>()
        )
    }
    pub fn list(&self) -> Value {
        let r = self.registry.lock().unwrap();
        json!(
            r.snapshot
                .plugins
                .values()
                .map(|p| json!({"manifest":p.manifest,"enabled":p.enabled,"version":p.version}))
                .collect::<Vec<_>>()
        )
    }
    pub(crate) async fn execute(
        &self,
        tool: &ToolContext,
        name: &str,
        args: Value,
    ) -> Result<Value> {
        self.refresh()?;
        match name {
            "list_js_plugins" => return Ok(self.list()),
            "exec_js" => {
                let source = field(&args, "source")?;
                if source.len() > 65536 {
                    return Err(invalid("Script is too long"));
                }
                return Prepared::new()?
                    .eval(tool, format!("(async () => {{\n{source}\n}})()"))
                    .await;
            }
            "run_js_plugin" => {
                let id = field(&args, "id")?;
                let (p, prepared) = {
                    let mut r = self.registry.lock().unwrap();
                    let p = r
                        .snapshot
                        .plugins
                        .get(id)
                        .filter(|p| p.enabled)
                        .cloned()
                        .ok_or_else(|| invalid("Plugin unavailable"))?;
                    (p, r.ready.remove(id))
                };
                check_schema(&p.manifest.parameters, Some(&args["args"]), 0)?;
                let vm = match prepared {
                    Some(p) => p,
                    None => Prepared::module(&p.source).await?,
                };
                if !self
                    .registry
                    .lock()
                    .unwrap()
                    .snapshot
                    .plugins
                    .get(id)
                    .is_some_and(|now| now.enabled && now.version == p.version)
                {
                    return Err(conflict());
                }
                return vm
                    .eval(
                        tool,
                        format!(
                            "__bernPluginRun(JSON.parse({}))",
                            json!(args["args"].to_string())
                        ),
                    )
                    .await;
            }
            "install_js_plugin" | "remove_js_plugin" | "set_js_plugin_enabled" => {}
            _ => return Err(Error::new("unknown_tool", name)),
        }
        let id = if name == "install_js_plugin" {
            field(&args["manifest"], "id")?
        } else {
            field(&args, "id")?
        };
        let base = self.registry.lock().unwrap().snapshot.clone();
        let mut next = base.clone();
        let version = base.revision.checked_add(1).ok_or_else(conflict)?;
        let mut ready = None;
        match name {
            "install_js_plugin" => {
                let m: Manifest = serde_json::from_value(args["manifest"].clone())
                    .map_err(|_| invalid("Invalid manifest"))?;
                check_manifest(&m)?;
                let source = field(&args, "source")?;
                if source.len() > 65536
                    || (!next.plugins.contains_key(id) && next.plugins.len() >= 32)
                {
                    return Err(invalid("Plugin budget exceeded"));
                }
                ready = Some(Prepared::module(source).await?);
                tool.emit(Event::PluginInstallRequested { id: id.into() });
                next.plugins.insert(
                    id.into(),
                    Plugin {
                        manifest: m,
                        source: source.into(),
                        version,
                        enabled: true,
                    },
                );
            }
            "remove_js_plugin" => {
                next.plugins
                    .remove(id)
                    .ok_or_else(|| invalid("Unknown plugin"))?;
            }
            _ => {
                let p = next
                    .plugins
                    .get_mut(id)
                    .ok_or_else(|| invalid("Unknown plugin"))?;
                p.enabled = args["enabled"]
                    .as_bool()
                    .ok_or_else(|| invalid("Expected enabled flag"))?;
                p.version = version;
                if p.enabled {
                    ready = Some(Prepared::module(&p.source).await?)
                }
            }
        }
        tool.authorize(Action::Plugin {
            id: id.into(),
            operation: if name == "install_js_plugin" && base.plugins.contains_key(id) {
                "replace_js_plugin".into()
            } else {
                name.into()
            },
            details: args.clone(),
        })
        .await?;
        #[cfg(target_arch = "wasm32")]
        let _lease = if self.store.needs_browser_lock() {
            Some(web_lock::acquire().await?)
        } else {
            None
        };
        tool.scope.check()?;
        let mut r = self.registry.lock().unwrap();
        if r.snapshot.revision != base.revision {
            return Err(conflict());
        }
        next.revision = version;
        let bytes = serde_json::to_vec(&next).map_err(|_| invalid("Cannot serialize plugins"))?;
        self.store.replace(r.bytes.as_deref(), &bytes)?;
        r.bytes = Some(bytes);
        r.snapshot = next;
        r.ready.remove(id);
        if let Some(vm) = ready {
            r.ready.insert(id.into(), vm);
        }
        drop(r);
        tool.emit(Event::PluginsChanged);
        Ok(json!({"id":id,"revision":version}))
    }
}
pub(crate) fn schemas() -> Vec<Value> {
    let id = json!({"type":"string"});
    vec![
        schema(
            "exec_js",
            "Execute an async JavaScript function body. Use await bern.cli(...) and return a JSON value.",
            json!({"source":id}),
            &["source"],
        ),
        schema(
            "install_js_plugin",
            "Install or replace an ES module exporting run(args). The manifest requires id, name, description and a JSON parameter schema.",
            json!({"manifest":{"type":"object","properties":{"id":id,"name":id,"description":id,"parameters":{"type":"object"}},"required":["id","name","description","parameters"]},"source":id}),
            &["manifest", "source"],
        ),
        schema(
            "list_js_plugins",
            "List current plugins, parameters and versions.",
            json!({}),
            &[],
        ),
        schema(
            "run_js_plugin",
            "Invoke an enabled plugin.",
            json!({"id":id,"args":{"type":"object"}}),
            &["id", "args"],
        ),
        schema(
            "remove_js_plugin",
            "Uninstall a plugin.",
            json!({"id":id}),
            &["id"],
        ),
        schema(
            "set_js_plugin_enabled",
            "Enable or disable an installed plugin.",
            json!({"id":id,"enabled":{"type":"boolean"}}),
            &["id", "enabled"],
        ),
    ]
}

#[cfg(target_arch = "wasm32")]
mod web_lock {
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
    pub(super) struct Guard(Lease);
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.close()
        }
    }
    pub(super) async fn acquire() -> Result<Guard> {
        let name = format!(
            "bern:plugins:{}",
            bern_command::storage::application_id().unwrap_or_default()
        );
        let failure = |_| {
            Error::new(
                "plugin_storage",
                "Could not obtain the browser storage lock",
            )
        };
        let guard = Guard(lease(&name).map_err(failure)?);
        JsFuture::from(guard.0.ready()).await.map_err(failure)?;
        Ok(guard)
    }
}
