//! Capability-scoped QuickJS context used for untrusted application automation.
use super::*;
#[cfg(not(target_arch = "wasm32"))]
pub struct Sandbox {
    #[cfg(feature = "quickjs")]
    context: Context,
    #[cfg(feature = "quickjs")]
    stop: Arc<std::sync::atomic::AtomicBool>,
}
#[cfg(not(target_arch = "wasm32"))]
impl Sandbox {
    pub fn new(_dispatcher: Arc<dyn CliDispatcher>) -> std::result::Result<Self, Error> {
        #[cfg(feature = "quickjs")]
        {
            let policy = Arc::new(RwLock::new(CliPolicy::allow_all()));
            let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let worker = quickjs::worker(
                policy.clone(),
                quickjs::WorkerHost::Sandbox {
                    dispatcher: _dispatcher,
                    stop: stop.clone(),
                },
                ScriptLimits::default(),
            )?;
            Ok(Self {
                context: Context { policy, worker },
                stop,
            })
        }
        #[cfg(not(feature = "quickjs"))]
        Err(Error("Native QuickJS host is disabled".into()))
    }
    pub async fn evaluate(&self, _source: String, _module: bool) -> Result {
        #[cfg(feature = "quickjs")]
        {
            self.context
                .evaluate(
                    _source,
                    if _module {
                        EvalMode::Module
                    } else {
                        EvalMode::Global
                    },
                )
                .await
        }
        #[cfg(not(feature = "quickjs"))]
        Err(Error("Native QuickJS host is disabled".into()))
    }
}
#[cfg(target_arch = "wasm32")]
pub use browser::Sandbox;
#[cfg(target_arch = "wasm32")]
mod browser {
    use super::*;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::{JsFuture, future_to_promise};
    #[wasm_bindgen(module = "/src/sandbox_host.js")]
    extern "C" {
        #[wasm_bindgen(catch)]
        fn sandbox_create(
            worker: &str,
            wasm: &[u8],
            bootstrap: &str,
            dispatch: &js_sys::Function,
        ) -> std::result::Result<u32, JsValue>;
        #[wasm_bindgen(catch)]
        fn sandbox_evaluate(
            id: u32,
            source: &str,
            module: bool,
        ) -> std::result::Result<js_sys::Promise, JsValue>;
        fn sandbox_dispose(id: u32);
    }
    // The application owns Bern's browser engine on the main wasm event loop.
    thread_local! {static CALLBACKS:RefCell<BTreeMap<u32,Closure<dyn FnMut(String)->js_sys::Promise>>>=RefCell::new(BTreeMap::new());}
    use std::cell::RefCell;
    pub struct Sandbox {
        id: u32,
    }
    fn error(e: JsValue) -> Error {
        Error(
            e.as_string()
                .unwrap_or_else(|| "Sandbox execution failed".into()),
        )
    }
    impl Sandbox {
        pub fn new(host: Arc<dyn CliDispatcher>) -> std::result::Result<Self, Error> {
            let cb = Closure::wrap(Box::new(move |input: String| {
                let host = host.clone();
                future_to_promise(async move {
                    let input = serde_json::from_str(&input)
                        .map_err(|_| JsValue::from_str("Invalid CLI input"))?;
                    let (tx, rx) = futures_channel::oneshot::channel();
                    host.dispatch(
                        input,
                        Arc::new(CliPolicy::allow_all()),
                        Box::new(move |r| {
                            let _ = tx.send(r);
                        }),
                    );
                    let reply = rx.await.map_err(|_| JsValue::from_str("CLI stopped"))?;
                    Ok(JsValue::from_str(
                        &serde_json::to_string(&reply)
                            .map_err(|_| JsValue::from_str("Invalid CLI result"))?,
                    ))
                })
            }) as Box<dyn FnMut(String) -> js_sys::Promise>);
            let id = sandbox_create(
                include_str!("sandbox_worker.js"),
                include_bytes!("sandbox.wasm"),
                include_str!("native_bootstrap.js"),
                cb.as_ref().unchecked_ref(),
            )
            .map_err(error)?;
            CALLBACKS.with(|c| c.borrow_mut().insert(id, cb));
            Ok(Self { id })
        }
        pub async fn evaluate(&self, source: String, module: bool) -> Result {
            let v = JsFuture::from(sandbox_evaluate(self.id, &source, module).map_err(error)?)
                .await
                .map_err(error)?;
            serde_json::from_str(
                &v.as_string()
                    .ok_or_else(|| Error("Invalid sandbox result".into()))?,
            )
            .map_err(|e| Error(e.to_string()))
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            sandbox_dispose(self.id);
            CALLBACKS.with(|c| c.borrow_mut().remove(&self.id));
        }
    }
}

#[cfg(all(not(target_arch = "wasm32"), feature = "quickjs"))]
impl Drop for Sandbox {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
