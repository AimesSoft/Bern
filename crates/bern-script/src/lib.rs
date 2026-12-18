//! Persistent JavaScript contexts. Builds select QuickJS-NG on native targets
//! or a Web Worker on the browser target. Values cross the boundary as JSON,
//! each context has independent globals, and `globalThis.bern.cli(...)` invokes
//! the application's in-process command catalog according to the context's
//! [`CliPolicy`].

pub use bern_protocol::cli::{
    CliCall, CliDispatcher, CliError, CliFilter, CliInput, CliPolicy, CliTargetKind,
    DEFAULT_CLI_TIMEOUT_MS, DEFAULT_MAX_IN_FLIGHT, split_line,
};
use serde::{Deserialize, Serialize};
pub use serde_json::Value;
#[cfg(feature = "sandbox")]
pub mod sandbox;
use std::sync::atomic::{AtomicU64, Ordering};
use std::{
    collections::{BTreeMap, VecDeque},
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex, OnceLock, RwLock},
    task::{Context as TaskContext, Poll, Waker},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for Error {}
type Result = std::result::Result<Value, Error>;

struct State {
    result: Option<Result>,
    waker: Option<Waker>,
}
type Shared = Arc<Mutex<State>>;

fn finish(state: &Shared, value: Result) {
    let waker = {
        let mut state = state.lock().unwrap();
        if state.result.is_some() {
            return;
        }
        state.result = Some(value);
        state.waker.take()
    };
    if let Some(waker) = waker {
        waker.wake();
    }
}

/// Await this without blocking the frontend's UI thread.
pub struct Evaluation {
    state: Shared,
}
impl Future for Evaluation {
    type Output = Result;
    fn poll(self: Pin<&mut Self>, cx: &mut TaskContext<'_>) -> Poll<Result> {
        let mut state = self.state.lock().unwrap();
        if let Some(result) = state.result.take() {
            Poll::Ready(result)
        } else {
            state.waker = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}
impl Evaluation {
    pub fn try_result(&self) -> Option<Result> {
        self.state.lock().unwrap().result.take()
    }
}

#[cfg(not(feature = "quickjs"))]
static NEXT: AtomicU64 = AtomicU64::new(1);
#[cfg(not(feature = "quickjs"))]
fn next() -> String {
    NEXT.fetch_add(1, Ordering::Relaxed).to_string()
}

/// Default heap memory limit per native QuickJS-NG context (64 MiB).
pub const DEFAULT_MEMORY_LIMIT: usize = 64 * 1024 * 1024;
/// Default JS call-stack limit per native QuickJS-NG context (512 KiB).
pub const DEFAULT_STACK_LIMIT: usize = 512 * 1024;
/// Default interrupt-tick budget per evaluation in a native QuickJS-NG context.
pub const DEFAULT_MAX_INTERRUPT_TICKS: u32 = 200;

/// Per-context execution guards enforced by the native QuickJS-NG host.
///
/// Any field left at `0` falls back to its corresponding `DEFAULT_*` guard so
/// runaway allocations or loops remain bounded. On browser targets
/// (`web_mode = "app"`), the browser's Web Worker engine manages memory and
/// stack budgets directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScriptLimits {
    /// Maximum heap bytes allocated by the context runtime.
    pub memory_limit: usize,
    /// Maximum JavaScript call-stack bytes for the context runtime.
    pub stack_limit: usize,
    /// Maximum QuickJS interrupt handler ticks allowed per evaluation step.
    pub max_interrupt_ticks: u32,
}

impl Default for ScriptLimits {
    fn default() -> Self {
        Self {
            memory_limit: DEFAULT_MEMORY_LIMIT,
            stack_limit: DEFAULT_STACK_LIMIT,
            max_interrupt_ticks: DEFAULT_MAX_INTERRUPT_TICKS,
        }
    }
}

impl ScriptLimits {
    /// Override the heap memory limit in bytes (`0` falls back to [`DEFAULT_MEMORY_LIMIT`]).
    pub const fn with_memory_limit(mut self, bytes: usize) -> Self {
        self.memory_limit = bytes;
        self
    }

    /// Override the JS stack limit in bytes (`0` falls back to [`DEFAULT_STACK_LIMIT`]).
    pub const fn with_stack_limit(mut self, bytes: usize) -> Self {
        self.stack_limit = bytes;
        self
    }

    /// Override the per-evaluation interrupt tick budget (`0` falls back to [`DEFAULT_MAX_INTERRUPT_TICKS`]).
    pub const fn with_max_interrupt_ticks(mut self, ticks: u32) -> Self {
        self.max_interrupt_ticks = ticks;
        self
    }
}

/// One isolated, persistent JavaScript context.
pub struct Context {
    policy: Arc<RwLock<CliPolicy>>,
    #[cfg(not(feature = "quickjs"))]
    id: String,
    #[cfg(feature = "quickjs")]
    worker: std::sync::mpsc::Sender<quickjs::Message>,
}

#[derive(Clone, Copy)]
pub(crate) enum EvalMode {
    Global,
    #[cfg(all(feature = "quickjs", feature = "sandbox"))]
    Module,
}

impl Context {
    /// Create a context with the default [`CliPolicy::allow_all`] policy and [`ScriptLimits::default`].
    pub fn new() -> std::result::Result<Self, Error> {
        Self::with_policy_and_limits(CliPolicy::allow_all(), ScriptLimits::default())
    }

    /// Create a context with [`CliPolicy::allow_all`] and custom [`ScriptLimits`].
    pub fn with_limits(limits: ScriptLimits) -> std::result::Result<Self, Error> {
        Self::with_policy_and_limits(CliPolicy::allow_all(), limits)
    }

    /// Create a context whose `bern.cli(...)` calls are governed by `policy`.
    pub fn with_policy(policy: CliPolicy) -> std::result::Result<Self, Error> {
        Self::with_policy_and_limits(policy, ScriptLimits::default())
    }

    /// Create a context governed by `policy` and bounded by `limits`.
    pub fn with_policy_and_limits(
        policy: CliPolicy,
        limits: ScriptLimits,
    ) -> std::result::Result<Self, Error> {
        let policy = Arc::new(RwLock::new(policy));
        #[cfg(feature = "quickjs")]
        let worker = quickjs::worker(
            Arc::clone(&policy),
            quickjs::WorkerHost::Application,
            limits,
        )?;
        #[cfg(not(feature = "quickjs"))]
        let id = {
            let _ = limits;
            let mut hub = hub().lock().unwrap();
            if !hub.available {
                return Err(Error(
                    "JavaScript host is not running; enable javascript in the target".into(),
                ));
            }
            let id = next();
            hub.contexts.insert(id.clone(), Arc::clone(&policy));
            id
        };
        Ok(Self {
            policy,
            #[cfg(not(feature = "quickjs"))]
            id,
            #[cfg(feature = "quickjs")]
            worker,
        })
    }

    /// Replace the active [`CliPolicy`] for future `bern.cli(...)` calls in this context.
    pub fn set_policy(&self, policy: CliPolicy) {
        *self.policy.write().unwrap() = policy;
    }

    /// Snapshot of the current [`CliPolicy`] for this context.
    pub fn policy(&self) -> CliPolicy {
        self.policy.read().unwrap().clone()
    }

    pub fn eval(&self, source: impl Into<String>) -> Evaluation {
        self.evaluate(source.into(), EvalMode::Global)
    }
    fn evaluate(&self, source: String, _mode: EvalMode) -> Evaluation {
        let state = Arc::new(Mutex::new(State {
            result: None,
            waker: None,
        }));
        #[cfg(feature = "quickjs")]
        if self
            .worker
            .send(quickjs::Message::Eval {
                source,
                mode: _mode,
                state: state.clone(),
            })
            .is_err()
        {
            finish(&state, Err(Error("JavaScript context stopped".into())));
        }
        #[cfg(not(feature = "quickjs"))]
        {
            let mut hub = hub().lock().unwrap();
            if hub.available {
                let id = next();
                hub.pending
                    .insert(id.clone(), (self.id.clone(), None, state.clone()));
                hub.queue.push_back(Outbound::Eval {
                    id,
                    context: self.id.clone(),
                    source: Some(source),
                });
            } else {
                finish(&state, Err(Error("JavaScript host stopped".into())));
            }
        }
        Evaluation { state }
    }
}

impl Drop for Context {
    fn drop(&mut self) {
        #[cfg(feature = "quickjs")]
        {
            let _ = self.worker.send(quickjs::Message::Stop);
        }
        #[cfg(not(feature = "quickjs"))]
        {
            let states = {
                let mut hub = hub().lock().unwrap();
                hub.contexts.remove(&self.id);
                hub.pending_cli.retain(|(ctx, _), _| ctx != &self.id);
                hub.queue.retain(|item| item.context() != self.id);
                if hub.available {
                    hub.queue.push_back(Outbound::Eval {
                        id: next(),
                        context: self.id.clone(),
                        source: None,
                    });
                }
                let ids: Vec<_> = hub
                    .pending
                    .iter()
                    .filter(|(_, p)| p.0 == self.id)
                    .map(|(id, _)| id.clone())
                    .collect();
                ids.into_iter()
                    .filter_map(|id| hub.pending.remove(&id).map(|p| p.2))
                    .collect::<Vec<_>>()
            };
            for state in states {
                finish(&state, Err(Error("JavaScript context disposed".into())));
            }
        }
    }
}

#[derive(Serialize)]
struct CliReplyPayload {
    call_id: String,
    context: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<CliError>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Outbound {
    #[cfg(not(feature = "quickjs"))]
    Eval {
        id: String,
        context: String,
        source: Option<String>,
    },
    CliReply {
        cli_reply: CliReplyPayload,
    },
}

#[cfg(not(feature = "quickjs"))]
impl Outbound {
    fn context(&self) -> &str {
        match self {
            Outbound::Eval { context, .. } => context,
            Outbound::CliReply { cli_reply } => &cli_reply.context,
        }
    }
}

#[derive(Default)]
struct Hub {
    available: bool,
    queue: VecDeque<Outbound>,
    pending: BTreeMap<String, (String, Option<f64>, Shared)>,
    contexts: BTreeMap<String, Arc<RwLock<CliPolicy>>>,
    pending_cli: BTreeMap<(String, String), (Option<f64>, u64)>,
}

fn hub() -> &'static Mutex<Hub> {
    static HUB: OnceLock<Mutex<Hub>> = OnceLock::new();
    HUB.get_or_init(Default::default)
}

type ActiveDispatcher = Option<(u64, Arc<dyn CliDispatcher>)>;

fn cli_registry() -> &'static Mutex<ActiveDispatcher> {
    static REGISTRY: OnceLock<Mutex<ActiveDispatcher>> = OnceLock::new();
    REGISTRY.get_or_init(|| Mutex::new(None))
}

static NEXT_CLI_REGISTRATION: AtomicU64 = AtomicU64::new(1);

/// Keeps a [`CliDispatcher`] registered until dropped.
pub struct CliRegistration {
    token: u64,
}

impl Drop for CliRegistration {
    fn drop(&mut self) {
        if let Ok(mut guard) = cli_registry().lock()
            && guard
                .as_ref()
                .is_some_and(|(token, _)| *token == self.token)
        {
            *guard = None;
        }
    }
}

/// Frontend and runtime host API; application code uses [`Context`] and [`CliPolicy`].
pub mod host {
    use super::*;

    /// Install the in-process CLI dispatcher used by `bern.cli(...)`.
    pub fn install_cli(dispatcher: Arc<dyn CliDispatcher>) -> CliRegistration {
        let token = NEXT_CLI_REGISTRATION.fetch_add(1, Ordering::Relaxed);
        *cli_registry().lock().unwrap() = Some((token, dispatcher));
        CliRegistration { token }
    }

    /// Dispatch a CLI call through the currently installed dispatcher.
    pub fn dispatch_cli(
        input: CliInput,
        policy: Arc<CliPolicy>,
        done: Box<dyn FnOnce(std::result::Result<Value, CliError>) + Send>,
    ) {
        let dispatcher = cli_registry()
            .lock()
            .unwrap()
            .as_ref()
            .map(|(_, dispatcher)| Arc::clone(dispatcher));
        match dispatcher {
            Some(dispatcher) => dispatcher.dispatch(input, policy, done),
            None => done(Err(CliError::new(
                "cli_unavailable",
                "no application CLI host is attached to bern.cli",
            ))),
        }
    }

    pub fn start() {
        hub().lock().unwrap().available = true;
    }

    pub fn stop() {
        let states = {
            let mut hub = hub().lock().unwrap();
            hub.available = false;
            hub.queue.clear();
            hub.contexts.clear();
            hub.pending_cli.clear();
            std::mem::take(&mut hub.pending)
        };
        for (_, (_, _, state)) in states {
            finish(&state, Err(Error("JavaScript host stopped".into())));
        }
    }

    /// A JSON batch, or an empty string. Called on the UI thread.
    pub fn poll(now_ms: f64) -> String {
        let (requests, expired) = {
            let mut hub = hub().lock().unwrap();
            let ids: Vec<_> = hub
                .pending
                .iter_mut()
                .filter_map(|(id, p)| {
                    let deadline = p.1.get_or_insert(now_ms + 30_000.0);
                    (now_ms >= *deadline).then(|| id.clone())
                })
                .collect();
            let expired: Vec<_> = ids
                .into_iter()
                .filter_map(|id| hub.pending.remove(&id))
                .collect();

            let expired_cli: Vec<_> = hub
                .pending_cli
                .iter_mut()
                .filter_map(|(key, (deadline, timeout_ms))| {
                    let limit = deadline.get_or_insert(now_ms + *timeout_ms as f64);
                    (now_ms >= *limit).then(|| (key.clone(), *timeout_ms))
                })
                .collect();
            for ((context, call_id), timeout_ms) in expired_cli {
                hub.pending_cli.remove(&(context.clone(), call_id.clone()));
                hub.queue.push_back(Outbound::CliReply {
                    cli_reply: CliReplyPayload {
                        call_id,
                        context,
                        value: None,
                        error: Some(CliError::new(
                            "cli_timeout",
                            format!("bern.cli timed out after {timeout_ms} ms"),
                        )),
                    },
                });
            }

            (hub.queue.drain(..).collect::<Vec<_>>(), expired)
        };
        for (_, _, state) in expired {
            finish(&state, Err(Error("JavaScript evaluation timed out".into())));
        }
        if requests.is_empty() {
            String::new()
        } else {
            serde_json::to_string(&requests).unwrap()
        }
    }

    pub fn complete(json: &str) {
        #[derive(Deserialize)]
        struct Reply {
            id: String,
            #[serde(default)]
            value: Value,
            error: Option<String>,
        }
        let Ok(reply) = serde_json::from_str::<Reply>(json) else {
            return;
        };
        let pending = hub().lock().unwrap().pending.remove(&reply.id);
        if let Some((_, _, state)) = pending {
            finish(
                &state,
                reply.error.map_or(Ok(reply.value), |e| Err(Error(e))),
            );
        }
    }

    /// Accept one `bern.cli(...)` request from an external JS host (such as a browser Worker).
    pub fn cli(json: &str) {
        #[derive(Deserialize)]
        struct Request {
            context: String,
            call_id: String,
            input: CliInput,
        }
        let Ok(request) = serde_json::from_str::<Request>(json) else {
            return;
        };
        let policy = {
            let mut hub = hub().lock().unwrap();
            let Some(policy_lock) = hub.contexts.get(&request.context) else {
                hub.queue.push_back(Outbound::CliReply {
                    cli_reply: CliReplyPayload {
                        call_id: request.call_id,
                        context: request.context,
                        value: None,
                        error: Some(CliError::new(
                            "cli_unavailable",
                            "JavaScript context is not active",
                        )),
                    },
                });
                return;
            };
            let policy = policy_lock.read().unwrap().clone();
            let in_flight = hub
                .pending_cli
                .keys()
                .filter(|(ctx, _)| ctx == &request.context)
                .count();
            if in_flight >= policy.max_in_flight() {
                hub.queue.push_back(Outbound::CliReply {
                    cli_reply: CliReplyPayload {
                        call_id: request.call_id,
                        context: request.context,
                        value: None,
                        error: Some(CliError::new(
                            "too_many_requests",
                            format!(
                                "too many concurrent bern.cli calls (limit {})",
                                policy.max_in_flight()
                            ),
                        )),
                    },
                });
                return;
            }
            hub.pending_cli.insert(
                (request.context.clone(), request.call_id.clone()),
                (None, policy.timeout_ms()),
            );
            Arc::new(policy)
        };
        let context = request.context;
        let call_id = request.call_id;
        dispatch_cli(
            request.input,
            policy,
            Box::new(move |result| {
                let mut hub = hub().lock().unwrap();
                if hub
                    .pending_cli
                    .remove(&(context.clone(), call_id.clone()))
                    .is_none()
                {
                    return;
                }
                let payload = match result {
                    Ok(value) => CliReplyPayload {
                        call_id,
                        context,
                        value: Some(value),
                        error: None,
                    },
                    Err(error) => CliReplyPayload {
                        call_id,
                        context,
                        value: None,
                        error: Some(error),
                    },
                };
                hub.queue
                    .push_back(Outbound::CliReply { cli_reply: payload });
            }),
        );
    }
}

#[cfg(feature = "quickjs")]
mod quickjs {
    use super::*;
    use std::cell::RefCell;
    use std::ffi::{CStr, CString, c_char, c_int, c_void};
    use std::sync::mpsc::{self, RecvTimeoutError};
    use std::time::{Duration, Instant};

    const BERN_QJS_OK: c_int = 0;
    const BERN_QJS_PENDING: c_int = 2;

    const NATIVE_BOOTSTRAP: &str = include_str!("native_bootstrap.js");

    #[repr(C)]
    struct BernQjs {
        _private: [u8; 0],
    }

    type BernCliStartFn = unsafe extern "C" fn(
        user_data: *mut c_void,
        call_id: u64,
        input_json: *const c_char,
        input_len: usize,
        err_buf: *mut c_char,
        err_buf_cap: usize,
    ) -> c_int;

    unsafe extern "C" {
        fn bern_qjs_new_with_limits(
            bootstrap_src: *const c_char,
            bootstrap_len: usize,
            cli_start: BernCliStartFn,
            cli_user_data: *mut c_void,
            memory_limit: usize,
            stack_limit: usize,
            max_interrupt_ticks: u32,
            out_err: *mut *mut c_char,
        ) -> *mut BernQjs;
        fn bern_qjs_free(qjs: *mut BernQjs);
        fn bern_qjs_free_str(s: *mut c_char);
        fn bern_qjs_eval(
            qjs: *mut BernQjs,
            source: *const c_char,
            source_len: usize,
            #[cfg(feature = "sandbox")] module: c_int,
            out_str: *mut *mut c_char,
            out_eval_id: *mut u64,
        ) -> c_int;
        fn bern_qjs_settle_cli(
            qjs: *mut BernQjs,
            call_id: u64,
            is_ok: c_int,
            payload_json: *const c_char,
            payload_len: usize,
            err_code: *const c_char,
            err_msg: *const c_char,
        );
        fn bern_qjs_poll_eval(qjs: *mut BernQjs, eval_id: u64, out_str: *mut *mut c_char) -> c_int;
        fn bern_qjs_drop_eval(qjs: *mut BernQjs, eval_id: u64);
        fn bern_qjs_gc(qjs: *mut BernQjs);
    }

    pub(crate) enum Message {
        Eval {
            mode: EvalMode,
            source: String,
            state: Shared,
        },
        CliReply {
            call_id: u64,
            result: std::result::Result<Value, CliError>,
        },
        Stop,
    }

    struct PendingCli {
        deadline: Instant,
        timeout_ms: u64,
    }

    struct CliBridgeState {
        host: WorkerHost,
        reply_tx: mpsc::Sender<Message>,
        policy: Arc<RwLock<CliPolicy>>,
        pending_cli: RefCell<BTreeMap<u64, PendingCli>>,
    }

    struct QjsHandle(*mut BernQjs);

    impl Drop for QjsHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { bern_qjs_free(self.0) };
                self.0 = std::ptr::null_mut();
            }
        }
    }

    unsafe fn take_c_string(ptr: *mut c_char) -> String {
        if ptr.is_null() {
            return String::new();
        }
        let text = unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned();
        unsafe { bern_qjs_free_str(ptr) };
        text
    }

    fn write_err_buf(err_buf: *mut c_char, err_buf_cap: usize, error: &CliError) {
        if err_buf.is_null() || err_buf_cap == 0 {
            return;
        }
        let json = serde_json::to_string(error).unwrap_or_else(|_| {
            r#"{"code":"cli_error","message":"CLI dispatch failed"}"#.to_string()
        });
        let bytes = json.as_bytes();
        let copy_len = bytes.len().min(err_buf_cap - 1);
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr().cast::<c_char>(), err_buf, copy_len);
            *err_buf.add(copy_len) = 0;
        }
    }

    unsafe extern "C" fn cli_start_trampoline(
        user_data: *mut c_void,
        call_id: u64,
        input_json: *const c_char,
        input_len: usize,
        err_buf: *mut c_char,
        err_buf_cap: usize,
    ) -> c_int {
        if user_data.is_null() || input_json.is_null() {
            write_err_buf(
                err_buf,
                err_buf_cap,
                &CliError::new("cli_unavailable", "CLI host is not installed"),
            );
            return 1;
        }
        let bridge = unsafe { &*(user_data as *const CliBridgeState) };
        let slice = unsafe { std::slice::from_raw_parts(input_json.cast::<u8>(), input_len) };
        let input: CliInput = match serde_json::from_slice(slice) {
            Ok(input) => input,
            Err(error) => {
                write_err_buf(
                    err_buf,
                    err_buf_cap,
                    &CliError::invalid_params(error.to_string()),
                );
                return 1;
            }
        };

        let current_policy = Arc::new(bridge.policy.read().unwrap().clone());
        if bridge.pending_cli.borrow().len() >= current_policy.max_in_flight() {
            write_err_buf(
                err_buf,
                err_buf_cap,
                &CliError::new(
                    "too_many_requests",
                    format!(
                        "too many concurrent bern.cli calls (limit {})",
                        current_policy.max_in_flight()
                    ),
                ),
            );
            return 1;
        }

        let timeout_ms = current_policy.timeout_ms();
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        bridge.pending_cli.borrow_mut().insert(
            call_id,
            PendingCli {
                deadline,
                timeout_ms,
            },
        );

        let tx = bridge.reply_tx.clone();
        let done = Box::new(move |result| {
            let _ = tx.send(Message::CliReply { call_id, result });
        });
        match &bridge.host {
            WorkerHost::Application => host::dispatch_cli(input, current_policy, done),
            #[cfg(feature = "sandbox")]
            WorkerHost::Sandbox { dispatcher, .. } => {
                dispatcher.dispatch(input, current_policy, done)
            }
        }
        0
    }

    // With only the application host this enum takes no space in a worker.
    pub(crate) enum WorkerHost {
        Application,
        #[cfg(feature = "sandbox")]
        Sandbox {
            dispatcher: Arc<dyn CliDispatcher>,
            stop: Arc<std::sync::atomic::AtomicBool>,
        },
    }
    pub(crate) fn worker(
        policy: Arc<RwLock<CliPolicy>>,
        host: WorkerHost,
        limits: ScriptLimits,
    ) -> std::result::Result<mpsc::Sender<Message>, Error> {
        let (tx, rx) = mpsc::channel::<Message>();
        let reply_tx = tx.clone();
        let mut builder = std::thread::Builder::new().name("bern-js".into());
        let effective_stack = if limits.stack_limit == 0 {
            DEFAULT_STACK_LIMIT
        } else {
            limits.stack_limit
        };
        if effective_stack > DEFAULT_STACK_LIMIT {
            builder = builder.stack_size(effective_stack.saturating_add(1024 * 1024));
        }
        builder
            .spawn(move || run_worker(rx, reply_tx, policy, host, limits))
            .map_err(|e| Error(e.to_string()))?;
        Ok(tx)
    }

    fn run_worker(
        rx: mpsc::Receiver<Message>,
        reply_tx: mpsc::Sender<Message>,
        policy: Arc<RwLock<CliPolicy>>,
        host: WorkerHost,
        limits: ScriptLimits,
    ) {
        let bridge = Box::new(CliBridgeState {
            host,
            reply_tx,
            policy,
            pending_cli: RefCell::new(BTreeMap::new()),
        });

        let mut bootstrap_nul = NATIVE_BOOTSTRAP.as_bytes().to_vec();
        bootstrap_nul.push(0);
        let mut init_err: *mut c_char = std::ptr::null_mut();
        let raw = unsafe {
            bern_qjs_new_with_limits(
                bootstrap_nul.as_ptr().cast::<c_char>(),
                NATIVE_BOOTSTRAP.len(),
                cli_start_trampoline,
                (&*bridge as *const CliBridgeState) as *mut c_void,
                limits.memory_limit,
                limits.stack_limit,
                limits.max_interrupt_ticks,
                &mut init_err,
            )
        };
        if raw.is_null() {
            let msg = unsafe { take_c_string(init_err) };
            // Drain incoming messages so callers do not hang if bootstrap ever failed.
            while let Ok(message) = rx.recv() {
                match message {
                    Message::Stop => break,
                    Message::Eval { state, .. } => {
                        finish(&state, Err(Error(format!("QuickJS init failed: {msg}"))));
                    }
                    Message::CliReply { .. } => {}
                }
            }
            return;
        }
        let qjs = QjsHandle(raw);
        #[cfg(feature = "sandbox")]
        if let WorkerHost::Sandbox { stop: flag, .. } = &bridge.host {
            unsafe extern "C" {
                fn bern_qjs_set_cancel(
                    qjs: *mut BernQjs,
                    cb: extern "C" fn(*const std::sync::atomic::AtomicBool) -> c_int,
                    state: *const std::sync::atomic::AtomicBool,
                );
            }
            extern "C" fn stopped(flag: *const std::sync::atomic::AtomicBool) -> c_int {
                // The worker owns this Arc until after its interpreter has been freed.
                unsafe { (*flag).load(Ordering::Acquire).into() }
            }
            unsafe { bern_qjs_set_cancel(raw, stopped, Arc::as_ptr(flag)) }
        }

        let mut pending_evals: Vec<(u64, Shared)> = Vec::new();
        let mut runs: u32 = 0;

        loop {
            let next_deadline = bridge
                .pending_cli
                .borrow()
                .values()
                .map(|entry| entry.deadline)
                .min();
            let message = match next_deadline {
                Some(deadline) => {
                    match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
                        Ok(message) => Some(message),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
                None => match rx.recv() {
                    Ok(message) => Some(message),
                    Err(_) => break,
                },
            };

            if let Some(message) = message {
                match message {
                    Message::Stop => break,
                    Message::Eval {
                        source,
                        state,
                        mode,
                    } => {
                        handle_eval(&source, mode, state, &qjs, &bridge, &mut pending_evals);
                        runs = runs.wrapping_add(1);
                    }
                    Message::CliReply { call_id, result } => {
                        let entry = bridge.pending_cli.borrow_mut().remove(&call_id);
                        if entry.is_some() {
                            settle_cli(&qjs, call_id, result);
                        }
                    }
                }
            }

            expire_timed_out_cli(&qjs, &bridge);
            settle_pending_evals(&qjs, &bridge, &mut pending_evals);

            if runs > 0
                && runs.is_multiple_of(64)
                && bridge.pending_cli.borrow().is_empty()
                && pending_evals.is_empty()
            {
                unsafe { bern_qjs_gc(qjs.0) };
            }
        }

        bridge.pending_cli.borrow_mut().clear();
        for (eval_id, state) in pending_evals.drain(..) {
            unsafe { bern_qjs_drop_eval(qjs.0, eval_id) };
            finish(&state, Err(Error("JavaScript context stopped".into())));
        }
        // Drop QjsHandle strictly before `bridge` so the opaque pointer remains valid during teardown.
        drop(qjs);
        drop(bridge);
    }

    fn settle_cli(qjs: &QjsHandle, call_id: u64, result: std::result::Result<Value, CliError>) {
        match result {
            Ok(value) => match serde_json::to_string(&value) {
                Ok(payload) => unsafe {
                    bern_qjs_settle_cli(
                        qjs.0,
                        call_id,
                        1,
                        payload.as_ptr().cast::<c_char>(),
                        payload.len(),
                        std::ptr::null(),
                        std::ptr::null(),
                    );
                },
                Err(error) => {
                    let code = CString::new("invalid_result").unwrap();
                    let msg = CString::new(error.to_string().replace('\0', " ")).unwrap();
                    unsafe {
                        bern_qjs_settle_cli(
                            qjs.0,
                            call_id,
                            0,
                            std::ptr::null(),
                            0,
                            code.as_ptr(),
                            msg.as_ptr(),
                        );
                    }
                }
            },
            Err(error) => {
                let code = CString::new(error.code.replace('\0', " ")).unwrap();
                let msg = CString::new(error.message.replace('\0', " ")).unwrap();
                unsafe {
                    bern_qjs_settle_cli(
                        qjs.0,
                        call_id,
                        0,
                        std::ptr::null(),
                        0,
                        code.as_ptr(),
                        msg.as_ptr(),
                    );
                }
            }
        }
    }

    fn expire_timed_out_cli(qjs: &QjsHandle, bridge: &CliBridgeState) {
        let now = Instant::now();
        let expired: Vec<(u64, u64)> = {
            let mut map = bridge.pending_cli.borrow_mut();
            let ids: Vec<u64> = map
                .iter()
                .filter_map(|(&id, entry)| (entry.deadline <= now).then_some(id))
                .collect();
            ids.into_iter()
                .filter_map(|id| map.remove(&id).map(|entry| (id, entry.timeout_ms)))
                .collect()
        };
        for (call_id, timeout_ms) in expired {
            settle_cli(
                qjs,
                call_id,
                Err(CliError::new(
                    "cli_timeout",
                    format!("bern.cli timed out after {timeout_ms} ms"),
                )),
            );
        }
    }

    fn parse_eval_json(raw: String) -> Result {
        serde_json::from_str(&raw).map_err(|e| Error(e.to_string()))
    }

    fn handle_eval(
        source: &str,
        _mode: EvalMode,
        state: Shared,
        qjs: &QjsHandle,
        bridge: &CliBridgeState,
        pending_evals: &mut Vec<(u64, Shared)>,
    ) {
        let mut source_nul = source.as_bytes().to_vec();
        source_nul.push(0);
        let mut out_str: *mut c_char = std::ptr::null_mut();
        let mut eval_id: u64 = 0;

        let rc = unsafe {
            bern_qjs_eval(
                qjs.0,
                source_nul.as_ptr().cast::<c_char>(),
                source.len(),
                #[cfg(feature = "sandbox")]
                matches!(_mode, EvalMode::Module).into(),
                &mut out_str,
                &mut eval_id,
            )
        };

        if rc == BERN_QJS_OK {
            let text = unsafe { take_c_string(out_str) };
            finish(&state, parse_eval_json(text));
        } else if rc == BERN_QJS_PENDING {
            if bridge.pending_cli.borrow().is_empty() {
                unsafe { bern_qjs_drop_eval(qjs.0, eval_id) };
                finish(
                    &state,
                    Err(Error(
                        "Promise did not settle; no external async host is installed".into(),
                    )),
                );
            } else {
                pending_evals.push((eval_id, state));
            }
        } else {
            let err = unsafe { take_c_string(out_str) };
            finish(&state, Err(Error(err)));
        }
    }

    fn settle_pending_evals(
        qjs: &QjsHandle,
        bridge: &CliBridgeState,
        pending_evals: &mut Vec<(u64, Shared)>,
    ) {
        let no_more_cli = bridge.pending_cli.borrow().is_empty();
        let mut index = 0;
        while index < pending_evals.len() {
            let eval_id = pending_evals[index].0;
            let mut out_str: *mut c_char = std::ptr::null_mut();
            let rc = unsafe { bern_qjs_poll_eval(qjs.0, eval_id, &mut out_str) };
            if rc == BERN_QJS_OK {
                let (_, state) = pending_evals.remove(index);
                let text = unsafe { take_c_string(out_str) };
                finish(&state, parse_eval_json(text));
            } else if rc == BERN_QJS_PENDING {
                if no_more_cli {
                    let (id, state) = pending_evals.remove(index);
                    unsafe { bern_qjs_drop_eval(qjs.0, id) };
                    finish(
                        &state,
                        Err(Error(
                            "Promise did not settle; no external async host is installed".into(),
                        )),
                    );
                } else {
                    index += 1;
                }
            } else {
                let (_, state) = pending_evals.remove(index);
                let err = unsafe { take_c_string(out_str) };
                finish(&state, Err(Error(err)));
            }
        }
    }
}

/// HTML runtime shared by native WebView adapters.
pub const HOST_RUNTIME: &str = include_str!("runtime.js");
