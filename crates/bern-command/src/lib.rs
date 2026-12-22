//! One engine instance, many entries.
//!
//! [`Host`] owns the application engine on a dedicated thread, validates
//! every invocation against the catalog at the receiving boundary, runs
//! commands one after another and publishes consistent, versioned state
//! updates. The UI, CLI and JSON channel all call the same
//! host; none of them re-implements business logic.
//!
//! On WebAssembly there are no threads: the engine runs on the calling
//! thread instead, one job at a time, and requests made while a job runs
//! (from a reply or a state listener) wait in order until it finishes.
//!
//! Queries are read-only. Their providers start on the engine thread in
//! arrival order, so they see the state left by the commands before them,
//! but they answer through a [`QueryAnswer`] that may be completed later
//! and from any thread. A query request carries a [`Cancellation`]; the
//! provider can stop early, and an answer that arrives after cancellation
//! is reported as `cancelled` instead of as a result.

pub mod audio_output;
mod composite;
pub mod external_ai;
pub mod files;
pub mod global_shortcut;
pub mod logs;
pub mod now_playing;
pub mod outbox;
pub mod overlay;
pub mod platform;
pub mod resources;
pub mod secrets;
pub mod storage;
pub mod trace;
pub mod wake;
pub mod web_ui;
pub mod window;

pub use composite::{Composite, ModuleEngine};

use bern_protocol::{
    Cancellation, CommandError, CommandOutcome, CommandStatus, Invocation, ProtocolDescriptor,
    StateUpdate, Value,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Implemented by the code `#[bern::protocol]` generates for an engine.
pub trait EngineProtocol: Send + 'static {
    fn descriptor(&self) -> &'static ProtocolDescriptor;
    /// Run a command whose parameters already match the catalog.
    fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError>;
    /// Start a read-only query whose parameters already match the catalog.
    /// The provider answers through `answer`, now or later.
    fn query(&self, invocation: &Invocation, answer: QueryAnswer) {
        let _ = invocation;
        answer.send(Err(CommandError::new(
            "unknown_command",
            "this engine provides no queries",
        )));
    }
    /// Current value of every state field, in descriptor order.
    fn snapshot(&self) -> Vec<Value>;
    /// The fields the last `invoke` may have changed, with their positions;
    /// `None` for all of them. A composite engine snapshots only the modules
    /// the command and its follow-ups touched.
    fn invoked_fields(&mut self) -> Option<Vec<(usize, Value)>> {
        None
    }
    /// The fields `wake` may have changed, with their positions; `None` for
    /// all of them. A snapshot of a large state costs too much for an
    /// engine woken many times a second.
    fn woken_fields(&mut self) -> Option<Vec<(usize, Value)>> {
        None
    }
    /// `wake` took in nothing, so the last snapshot still holds.
    fn quiet(&self) -> bool {
        false
    }
    /// The optional modules the application starts with, as saved by
    /// [`EngineProtocol::modules_changed`]; `None` keeps each module's
    /// default.
    fn initial_modules(&self) -> Option<Vec<String>> {
        None
    }
    /// The optional modules running after a change, for the application to
    /// save.
    fn modules_changed(&mut self, enabled: &[String]) {
        let _ = enabled;
    }
    /// Take in the results of work the engine started elsewhere, once its
    /// [`wake::Waker`] was woken, and once as the host starts. Runs on the
    /// engine thread; the state is published afterwards.
    fn wake(&mut self) {}
    /// Current value of every state field for a specific UI/WebUI session
    /// (`None` for the primary/default view).
    fn snapshot_for(&self, session_id: Option<&str>) -> Vec<Value> {
        let _ = session_id;
        self.snapshot()
    }
    /// Values of this engine's `#[per_session]` fields for `session_id`,
    /// optionally restricted to the field indices in `indices`.
    fn snapshot_session_fields(
        &self,
        _session_id: &str,
        _indices: Option<&[usize]>,
    ) -> Vec<(usize, Value)> {
        Vec::new()
    }
    /// Values of this engine's `#[per_session]` + `#[stream]` fields for
    /// `session_id` during a quiet wake.
    fn snapshot_session_stream_fields(&self, _session_id: &str) -> Vec<(usize, Value)> {
        Vec::new()
    }
    /// Called when a UI or WebUI session attaches to this host.
    fn session_opened(&mut self, _session_id: &str) {}
    /// Called when a UI or WebUI session disconnects so the engine can release
    /// any per-session state or background tasks.
    fn session_closed(&mut self, _session_id: &str) {}
    /// Non-invoking sessions whose `#[per_session]` fields may have changed
    /// since the last publication. `None` checks all currently open sessions.
    fn take_dirty_sessions(&mut self) -> Option<Vec<String>> {
        None
    }
}

/// Which entry a request came through, for diagnostics and policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Ui,
    Cli,
    Json,
    /// A WebUI page, in a browser.
    Web,
    /// A JavaScript context calling the in-process CLI interface.
    Script,
    #[cfg(feature = "agent")]
    Agent,
    Test,
}

impl Entry {
    pub fn name(self) -> &'static str {
        match self {
            Entry::Ui => "ui",
            Entry::Cli => "cli",
            Entry::Json => "json",
            Entry::Web => "web",
            Entry::Script => "script",
            #[cfg(feature = "agent")]
            Entry::Agent => "agent",
            Entry::Test => "test",
        }
    }
}

thread_local! {
    static CURRENT_ENTRY: std::cell::Cell<Option<Entry>> = const { std::cell::Cell::new(None) };
    static CURRENT_SESSION: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    static CURRENT_IS_PRIMARY: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
}

/// The entry of the command the engine is running, on the engine's thread.
/// An engine that treats a page differently from a window reads it here; the
/// last command's entry stays until the next one.
pub fn current_entry() -> Option<Entry> {
    CURRENT_ENTRY.get()
}

/// The UI or WebUI session that issued the command currently running on the
/// engine thread, if any. When a request comes from CLI/IPC without targeting a
/// specific session, this resolves to the host's primary session if one is set.
pub fn current_session() -> Option<String> {
    CURRENT_SESSION.with(|cell| cell.borrow().clone())
}

/// Whether the command currently running on the engine thread targets the
/// primary (local device / default) session rather than an isolated remote
/// WebUI session.
pub fn current_is_primary_session() -> bool {
    CURRENT_IS_PRIMARY.get()
}

pub(crate) fn with_session_context<R>(
    session_id: Option<String>,
    is_primary: bool,
    body: impl FnOnce() -> R,
) -> R {
    struct Guard {
        prev_session: Option<String>,
        prev_primary: bool,
    }
    impl Drop for Guard {
        fn drop(&mut self) {
            let prev = self.prev_session.take();
            CURRENT_SESSION.with(|cell| *cell.borrow_mut() = prev);
            CURRENT_IS_PRIMARY.set(self.prev_primary);
        }
    }
    let prev_session =
        CURRENT_SESSION.with(|cell| std::mem::replace(&mut *cell.borrow_mut(), session_id));
    let prev_primary = CURRENT_IS_PRIMARY.replace(is_primary);
    let _guard = Guard {
        prev_session,
        prev_primary,
    };
    body()
}

/// Caller information established by the host or transport, never taken
/// from command parameters.
#[derive(Clone, Debug)]
pub struct CallContext {
    pub entry: Entry,
    pub request_id: String,
    /// The UI or WebUI session issuing this call, when known.
    pub session_id: Option<String>,
}

impl CallContext {
    pub fn new(entry: Entry, request_id: impl Into<String>) -> Self {
        Self {
            entry,
            request_id: request_id.into(),
            session_id: None,
        }
    }

    pub fn with_session(mut self, session_id: impl Into<String>) -> Self {
        self.session_id = Some(session_id.into());
        self
    }
}

type Reply = Box<dyn FnOnce(CommandOutcome) + Send>;
type Listener = Arc<dyn Fn(&StateUpdate) + Send + Sync>;

struct RegisteredListener {
    id: u64,
    session_id: Option<String>,
    listener: Listener,
}

enum Job {
    Invoke {
        invocation: Invocation,
        context: CallContext,
        cancellation: Cancellation,
        reply: Reply,
        trace: Option<trace::JobTrace>,
    },
    /// A UI or WebUI session attached; initializes per-session state cache.
    SessionOpened {
        session_id: String,
        done: Option<Sender<()>>,
    },
    /// A UI or WebUI session disconnected; clears per-session state cache.
    SessionClosed {
        session_id: String,
    },
    /// Background work asked the engine to take in its results.
    Wake,
    Stop,
}

/// The pending answer of one query request. The provider answers exactly
/// once, from any thread; dropping it unanswered fails the request with
/// `query_dropped` (or `cancelled` when nobody waits for it any more).
pub struct QueryAnswer {
    reply: Option<Reply>,
    shared: Arc<Shared>,
    command: usize,
    cancellation: Cancellation,
    /// The traced job's sequence number and catalog.
    trace: Option<(u64, u16)>,
}

impl QueryAnswer {
    /// Whether the requester no longer wants this answer. Providers doing
    /// expensive work check it and stop early.
    pub fn is_cancelled(&self) -> bool {
        self.cancellation.is_cancelled()
    }

    /// The request's cancellation flag, for work that outlives a check.
    pub fn cancellation(&self) -> Cancellation {
        self.cancellation.clone()
    }

    /// Answer the query. The value is checked against the declared result.
    pub fn send(mut self, result: Result<Value, CommandError>) {
        self.finish(result);
    }

    fn finish(&mut self, result: Result<Value, CommandError>) {
        let Some(reply) = self.reply.take() else {
            return;
        };
        let descriptor = self.shared.descriptor;
        let spec = &descriptor.commands[self.command];
        let result = if self.cancellation.is_cancelled() {
            Err(cancelled())
        } else {
            result.and_then(|value| {
                value
                    .check(&spec.result, &descriptor.types)
                    .map_err(|error| {
                        CommandError::new(
                            "invalid_result",
                            format!("`{}` returned an invalid result: {error}", spec.id),
                        )
                    })?;
                Ok(value)
            })
        };
        if let Some((seq, catalog)) = self.trace {
            let at = trace::now_ns();
            trace::record(trace::Record {
                t0: at,
                t1: at,
                key: seq,
                a: match &result {
                    Ok(_) => 0,
                    Err(error) if error.code == "cancelled" => 2,
                    Err(_) => 1,
                },
                kind: trace::kind::QUERY_ANSWER,
                catalog,
                name: self.command as u32,
                ..trace::Record::default()
            });
        }
        let revision = self
            .shared
            .state
            .lock()
            .map(|state| state.revision)
            .unwrap_or(0);
        reply(CommandOutcome {
            status: CommandStatus::Completed,
            revision,
            result,
        });
    }
}

impl Drop for QueryAnswer {
    fn drop(&mut self) {
        let error = if thread::panicking() {
            CommandError::new("engine_failed", "the query panicked")
        } else {
            CommandError::new(
                "query_dropped",
                "the query provider dropped the request without answering",
            )
        };
        self.finish(Err(error));
    }
}

fn stopped_outcome(revision: u64) -> CommandOutcome {
    CommandOutcome {
        status: CommandStatus::Completed,
        revision,
        result: Err(CommandError::new(
            "engine_stopped",
            "the engine has stopped",
        )),
    }
}

fn cancelled() -> CommandError {
    CommandError::new("cancelled", "the request was cancelled")
}

struct HostState {
    revision: u64,
    /// Shared fields and primary/default session values for `#[per_session]` fields.
    base: Vec<Value>,
    /// Cached `#[per_session]` field values per non-primary session id.
    sessions: BTreeMap<String, BTreeMap<usize, Value>>,
}

struct Shared {
    engine_id: String,
    descriptor: &'static ProtocolDescriptor,
    has_per_session: bool,
    /// The id trace records name the catalog by.
    catalog: u16,
    primary_session: Mutex<Option<String>>,
    state: Mutex<HostState>,
    listeners: Mutex<Vec<RegisteredListener>>,
    next_listener: AtomicU64,
}

impl Shared {
    /// Normalize a caller or listener session id into `None` (primary/default view)
    /// or `Some(sid)` (an isolated non-primary session).
    fn effective_session(&self, session_id: Option<&str>) -> Option<String> {
        let sid = session_id?;
        let primary = self.primary_session.lock().expect("primary session lock");
        if primary.as_deref() == Some(sid) {
            None
        } else {
            Some(sid.to_string())
        }
    }

    fn resolve_current_session(&self, session_id: Option<&str>) -> (Option<String>, bool) {
        let primary = self.primary_session.lock().expect("primary session lock");
        match session_id {
            None => (primary.clone(), true),
            Some(sid) if primary.as_deref() == Some(sid) => (Some(sid.to_string()), true),
            Some(sid) => (Some(sid.to_string()), false),
        }
    }
}

/// Handle to a running engine. Cloning shares the same instance.
#[derive(Clone)]
pub struct Host {
    shared: Arc<Shared>,
    jobs: Jobs,
}

/// Where jobs go: the engine thread, or the caller's thread when there
/// are no threads.
#[derive(Clone)]
enum Jobs {
    Thread(Arc<Sender<Job>>),
    Local(Arc<LocalJobs>),
}

struct LocalJobs {
    worker: Mutex<Box<dyn FnMut(Job) -> bool + Send>>,
    pending: Mutex<VecDeque<Job>>,
    draining: AtomicBool,
    stopped: AtomicBool,
}

impl LocalJobs {
    /// Queue a job and, unless a job is already running further up the
    /// stack, run queued jobs until none are left.
    // Return ownership like mpsc::send, without allocating another error wrapper.
    #[allow(clippy::result_large_err)]
    fn push(&self, job: Job) -> Result<(), Job> {
        if self.stopped.load(Ordering::Acquire) {
            return Err(job);
        }
        self.pending.lock().expect("job lock").push_back(job);
        if self.draining.swap(true, Ordering::AcqRel) {
            // A job is running further up the stack; it drains this one.
            return Ok(());
        }
        loop {
            let Some(job) = self.pending.lock().expect("job lock").pop_front() else {
                break;
            };
            if self.stopped.load(Ordering::Acquire) {
                // Queued behind a stop: answer as the stopped engine does.
                if let Job::Invoke { reply, .. } = job {
                    reply(stopped_outcome(0));
                }
                continue;
            }
            let keep = (self.worker.lock().expect("worker lock"))(job);
            if !keep {
                self.stopped.store(true, Ordering::Release);
            }
        }
        self.draining.store(false, Ordering::Release);
        Ok(())
    }
}

/// Keeps a state listener registered until dropped.
pub struct Subscription {
    shared: Arc<Shared>,
    id: u64,
}

impl Drop for Subscription {
    fn drop(&mut self) {
        if let Ok(mut listeners) = self.shared.listeners.lock() {
            listeners.retain(|entry| entry.id != self.id);
        }
    }
}

#[cfg(target_arch = "wasm32")]
fn new_engine_id() -> String {
    #[link(wasm_import_module = "bern")]
    unsafe extern "C" {
        /// A random 32-bit value from the host page.
        fn random_u32() -> u32;
    }
    // SAFETY: the page provides `bern.random_u32` with this signature.
    let (high, low) = unsafe { (random_u32(), random_u32()) };
    format!("{high:08x}{:06x}", low & 0xff_ffff)
}

#[cfg(not(target_arch = "wasm32"))]
fn new_engine_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos() as u64)
        .unwrap_or(0);
    let sequence = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        "{:08x}{:04x}{:02x}",
        nanos as u32 ^ (nanos >> 32) as u32,
        std::process::id() & 0xffff,
        sequence & 0xff
    )
}

impl Host {
    /// Start the engine on its own thread, or on the calling thread where
    /// there are no threads.
    pub fn start(engine: impl EngineProtocol) -> Host {
        if cfg!(target_arch = "wasm32") {
            Self::start_local(engine)
        } else {
            Self::start_thread(engine)
        }
    }

    fn shared(engine: &impl EngineProtocol) -> Arc<Shared> {
        let descriptor = engine.descriptor();
        let initial = engine.snapshot();
        debug_assert_eq!(initial.len(), descriptor.state.len());
        let catalog = trace::register_catalog(descriptor);
        trace::auto_start();
        logs::install_panic_hook();
        logs::record(
            logs::Level::Info,
            logs::Source::Runtime,
            "bern.host",
            format!("engine started ({})", descriptor.namespace),
        );
        Arc::new(Shared {
            engine_id: new_engine_id(),
            descriptor,
            has_per_session: descriptor.has_per_session_state(),
            catalog,
            primary_session: Mutex::new(None),
            state: Mutex::new(HostState {
                revision: 0,
                base: initial,
                sessions: BTreeMap::new(),
            }),
            listeners: Mutex::new(Vec::new()),
            next_listener: AtomicU64::new(1),
        })
    }

    fn start_thread(engine: impl EngineProtocol) -> Host {
        let shared = Self::shared(&engine);
        let (jobs, receiver) = channel::<Job>();
        let jobs = Arc::new(jobs);
        // The waker must not keep the engine thread alive once every host
        // handle is gone.
        let weak = Arc::downgrade(&jobs);
        let waker = wake::Waker::new(move || {
            weak.upgrade()
                .is_some_and(|jobs| jobs.send(Job::Wake).is_ok())
        });
        let mut worker = Worker::new(engine, Arc::clone(&shared), waker.clone());
        thread::Builder::new()
            .name("bern-engine".into())
            .spawn(move || {
                while let Ok(job) = receiver.recv() {
                    if !worker.handle(job) {
                        break;
                    }
                }
            })
            .expect("start engine thread");
        waker.wake();
        Host {
            shared,
            jobs: Jobs::Thread(jobs),
        }
    }

    /// Run jobs on the thread that dispatches them. Replies and listeners
    /// run before `dispatch` returns, except for requests made while a job
    /// is running, which run right after it. Blocking calls must not be
    /// made from a reply or listener in this mode.
    pub fn start_local(engine: impl EngineProtocol) -> Host {
        let shared = Self::shared(&engine);
        let mut waker = None;
        let local = Arc::new_cyclic(|weak: &std::sync::Weak<LocalJobs>| {
            let weak = weak.clone();
            let wakes = wake::Waker::new(move || {
                weak.upgrade()
                    .is_some_and(|local| local.push(Job::Wake).is_ok())
            });
            waker = Some(wakes.clone());
            let mut worker = Worker::new(engine, Arc::clone(&shared), wakes);
            LocalJobs {
                worker: Mutex::new(Box::new(move |job| {
                    trace::local_engine(|| worker.handle(job))
                })),
                pending: Mutex::new(VecDeque::new()),
                draining: AtomicBool::new(false),
                stopped: AtomicBool::new(false),
            }
        });
        if let Some(waker) = waker {
            waker.wake();
        }
        Host {
            shared,
            jobs: Jobs::Local(local),
        }
    }

    // Preserve the rejected job so its reply can be completed by the caller.
    #[allow(clippy::result_large_err)]
    fn send(&self, job: Job) -> Result<(), Job> {
        match &self.jobs {
            Jobs::Thread(sender) => sender.send(job).map_err(|error| error.0),
            Jobs::Local(local) => local.push(job),
        }
    }

    pub fn engine_id(&self) -> &str {
        &self.shared.engine_id
    }

    pub fn descriptor(&self) -> &'static ProtocolDescriptor {
        self.shared.descriptor
    }

    /// Mark `session_id` as the host's primary (local device) session. Requests
    /// without an explicit session id (such as CLI/IPC calls) target this session.
    pub fn set_primary_session(&self, session_id: String) {
        *self
            .shared
            .primary_session
            .lock()
            .expect("primary session lock") = Some(session_id);
    }

    pub fn primary_session(&self) -> Option<String> {
        self.shared
            .primary_session
            .lock()
            .expect("primary session lock")
            .clone()
    }

    /// Notify the engine that `session_id` opened and initialize its per-session
    /// state snapshot before returning.
    pub fn open_session(&self, session_id: String) {
        let (tx, rx) = channel();
        if self
            .send(Job::SessionOpened {
                session_id,
                done: Some(tx),
            })
            .is_ok()
        {
            let _ = rx.recv();
        }
    }

    /// Notify the engine that `session_id` disconnected and release its cached
    /// per-session state.
    pub fn close_session(&self, session_id: &str) {
        let _ = self.send(Job::SessionClosed {
            session_id: session_id.to_string(),
        });
    }

    /// Current revision and full state (primary/default view).
    pub fn snapshot(&self) -> (u64, Vec<Value>) {
        self.snapshot_for(None)
    }

    /// Current revision and full state as seen by `session_id` (`None` or the
    /// primary session id returns the primary view).
    pub fn snapshot_for(&self, session_id: Option<&str>) -> (u64, Vec<Value>) {
        let effective = self.shared.effective_session(session_id);
        let state = self.shared.state.lock().expect("state lock");
        let mut values = state.base.clone();
        if self.shared.has_per_session
            && let Some(sid) = effective
            && let Some(overrides) = state.sessions.get(&sid)
        {
            for (&index, value) in overrides {
                if let Some(slot) = values.get_mut(index) {
                    *slot = value.clone();
                }
            }
        }
        (state.revision, values)
    }

    /// Find a command by its stable id.
    pub fn resolve(&self, command: &str) -> Option<usize> {
        self.shared
            .descriptor
            .command(command)
            .map(|(index, _)| index)
    }

    /// Check an invocation against the catalog without running it.
    pub fn validate(&self, invocation: &Invocation) -> Result<(), CommandError> {
        validate(self.shared.descriptor, invocation)
    }

    /// Whether the catalog entry at `command` is a read-only query.
    pub fn is_query(&self, command: usize) -> bool {
        self.shared
            .descriptor
            .commands
            .get(command)
            .is_some_and(|spec| spec.is_query())
    }

    /// Queue a command or query; `reply` runs once it finishes, on the
    /// engine thread for commands and on the answering thread for queries.
    pub fn dispatch(
        &self,
        invocation: Invocation,
        context: CallContext,
        reply: impl FnOnce(CommandOutcome) + Send + 'static,
    ) {
        self.dispatch_cancellable(invocation, context, Cancellation::new(), reply);
    }

    /// Queue a request whose query can be cancelled through `cancellation`.
    /// Commands are not cancellable and ignore it.
    pub fn dispatch_cancellable(
        &self,
        invocation: Invocation,
        context: CallContext,
        cancellation: Cancellation,
        reply: impl FnOnce(CommandOutcome) + Send + 'static,
    ) {
        let reply: Reply = Box::new(reply);
        let trace = if trace::on(trace::ENGINE) {
            trace::job(self.shared.catalog, invocation.command, &context)
        } else {
            None
        };
        if let Err(Job::Invoke { reply, .. }) = self.send(Job::Invoke {
            invocation,
            context,
            cancellation,
            reply,
            trace,
        }) {
            reply(stopped_outcome(self.snapshot().0));
        }
    }

    /// Queue a command and wait for its outcome.
    pub fn dispatch_blocking(
        &self,
        invocation: Invocation,
        context: CallContext,
    ) -> CommandOutcome {
        let (sender, receiver) = channel();
        self.dispatch(invocation, context, move |outcome| {
            let _ = sender.send(outcome);
        });
        receiver.recv().unwrap_or(stopped_outcome(0))
    }

    /// Run a query and wait at most `timeout` for its answer. A late answer
    /// is cancelled and reported as `query_timeout`; queries have no side
    /// effects, so asking again is always safe.
    pub fn query_blocking(
        &self,
        invocation: Invocation,
        context: CallContext,
        timeout: Duration,
    ) -> CommandOutcome {
        let (sender, receiver) = channel();
        let cancellation = Cancellation::new();
        self.dispatch_cancellable(invocation, context, cancellation.clone(), move |outcome| {
            let _ = sender.send(outcome);
        });
        receiver.recv_timeout(timeout).unwrap_or_else(|error| {
            cancellation.cancel();
            CommandOutcome {
                status: CommandStatus::Completed,
                revision: self.snapshot().0,
                result: Err(match error {
                    std::sync::mpsc::RecvTimeoutError::Timeout => CommandError::new(
                        "query_timeout",
                        format!(
                            "the query did not answer within {} ms; it was cancelled",
                            timeout.as_millis()
                        ),
                    ),
                    std::sync::mpsc::RecvTimeoutError::Disconnected => {
                        CommandError::new("engine_stopped", "the engine has stopped")
                    }
                }),
            }
        })
    }

    /// Receive every state update for the primary/default view, on the engine
    /// thread, until dropped.
    pub fn subscribe(
        &self,
        listener: impl Fn(&StateUpdate) + Send + Sync + 'static,
    ) -> Subscription {
        self.subscribe_session(None, listener)
    }

    /// Receive state updates scoped to `session_id` (shared fields plus that
    /// session's `#[per_session]` fields). Passing `None` or the primary session
    /// id subscribes to the primary view.
    pub fn subscribe_session(
        &self,
        session_id: Option<String>,
        listener: impl Fn(&StateUpdate) + Send + Sync + 'static,
    ) -> Subscription {
        let id = self.shared.next_listener.fetch_add(1, Ordering::Relaxed);
        self.shared
            .listeners
            .lock()
            .expect("listener lock")
            .push(RegisteredListener {
                id,
                session_id,
                listener: Arc::new(listener),
            });
        Subscription {
            shared: Arc::clone(&self.shared),
            id,
        }
    }

    /// Stop the engine thread after already queued commands.
    pub fn stop(&self) {
        logs::record(
            logs::Level::Info,
            logs::Source::Runtime,
            "bern.host",
            format!("engine stopping ({})", self.shared.descriptor.namespace),
        );
        logs::flush();
        let _ = self.send(Job::Stop);
    }
}

fn panic_payload_text(payload: &(dyn std::any::Any + Send)) -> &str {
    payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("non-string panic payload")
}

fn validate(descriptor: &ProtocolDescriptor, invocation: &Invocation) -> Result<(), CommandError> {
    let spec = descriptor
        .commands
        .get(invocation.command)
        .ok_or_else(|| CommandError::new("unknown_command", "unknown command index"))?;
    if invocation.params.len() != spec.params.len() {
        return Err(CommandError::invalid_params(format!(
            "`{}` expects {} parameters, got {}",
            spec.id,
            spec.params.len(),
            invocation.params.len()
        )));
    }
    for (value, param) in invocation.params.iter().zip(&spec.params) {
        value.check(&param.ty, &descriptor.types).map_err(|error| {
            CommandError::invalid_params(format!("`{}`: {}", param.name, error.message))
        })?;
    }
    Ok(())
}

/// The engine and the state it leaves for the next job.
struct Worker<E> {
    engine: E,
    shared: Arc<Shared>,
    poisoned: bool,
    waker: wake::Waker,
}

impl<E: EngineProtocol> Worker<E> {
    fn new(engine: E, shared: Arc<Shared>, waker: wake::Waker) -> Self {
        Self {
            engine,
            shared,
            poisoned: false,
            waker,
        }
    }

    /// Let the engine take in what its background work left, then publish.
    fn wake(&mut self) {
        self.waker.taken();
        if self.poisoned {
            return;
        }
        CURRENT_SESSION.with(|cell| *cell.borrow_mut() = None);
        CURRENT_IS_PRIMARY.set(false);
        let _span = trace::Span::enter("engine.wake");
        let engine = &mut self.engine;
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| engine.wake())) {
            self.poisoned = true;
            logs::record(
                logs::Level::Error,
                logs::Source::Panic,
                "bern.host",
                format!(
                    "engine.wake panicked: {}",
                    panic_payload_text(payload.as_ref())
                ),
            );
            return;
        }
        let _span = trace::Span::enter("engine.wake.publish");
        if self.shared.has_per_session {
            let dirty_sessions = self.engine.take_dirty_sessions();
            let quiet = self.engine.quiet();
            let woken = self.engine.woken_fields();
            publish_scoped_wake(&self.shared, &self.engine, woken, quiet, dirty_sessions);
            return;
        }
        match self.engine.woken_fields() {
            Some(fields) if self.published() => {
                publish_fields(&self.shared, fields);
            }
            _ => {
                publish(&self.shared, self.engine.snapshot());
            }
        }
    }

    /// Whether every field has been published once.
    fn published(&self) -> bool {
        !self
            .shared
            .state
            .lock()
            .expect("state lock")
            .base
            .is_empty()
    }

    /// Run one job; `false` once the engine should stop.
    fn handle(&mut self, job: Job) -> bool {
        let _entered = wake::enter(&self.waker);
        let job = match job {
            Job::Wake => {
                self.wake();
                return true;
            }
            Job::SessionOpened { session_id, done } => {
                if !self.poisoned {
                    let effective = self.shared.effective_session(Some(&session_id));
                    let (cur_sid, is_primary) =
                        self.shared.resolve_current_session(Some(&session_id));
                    CURRENT_SESSION.with(|cell| *cell.borrow_mut() = cur_sid);
                    CURRENT_IS_PRIMARY.set(is_primary);
                    if let Err(payload) =
                        catch_unwind(AssertUnwindSafe(|| self.engine.session_opened(&session_id)))
                    {
                        self.poisoned = true;
                        logs::record(
                            logs::Level::Error,
                            logs::Source::Panic,
                            "bern.host",
                            format!(
                                "session_opened panicked: {}",
                                panic_payload_text(payload.as_ref())
                            ),
                        );
                    } else if self.shared.has_per_session
                        && let Some(sid) = effective
                    {
                        let fields = self.engine.snapshot_session_fields(&sid, None);
                        let map: BTreeMap<usize, Value> = fields.into_iter().collect();
                        self.shared
                            .state
                            .lock()
                            .expect("state lock")
                            .sessions
                            .insert(sid, map);
                    }
                }
                if let Some(done) = done {
                    let _ = done.send(());
                }
                return true;
            }
            Job::SessionClosed { session_id } => {
                if !self.poisoned {
                    let effective = self.shared.effective_session(Some(&session_id));
                    let (cur_sid, is_primary) =
                        self.shared.resolve_current_session(Some(&session_id));
                    CURRENT_SESSION.with(|cell| *cell.borrow_mut() = cur_sid);
                    CURRENT_IS_PRIMARY.set(is_primary);
                    if let Err(payload) =
                        catch_unwind(AssertUnwindSafe(|| self.engine.session_closed(&session_id)))
                    {
                        self.poisoned = true;
                        logs::record(
                            logs::Level::Error,
                            logs::Source::Panic,
                            "bern.host",
                            format!(
                                "session_closed panicked: {}",
                                panic_payload_text(payload.as_ref())
                            ),
                        );
                    }
                    if let Some(sid) = effective {
                        self.shared
                            .state
                            .lock()
                            .expect("state lock")
                            .sessions
                            .remove(&sid);
                    }
                }
                return true;
            }
            job => job,
        };
        let Job::Invoke {
            invocation,
            context,
            cancellation,
            reply,
            trace: traced,
        } = job
        else {
            return false;
        };
        let effective_session = self.shared.effective_session(context.session_id.as_deref());
        let (cur_sid, is_primary) = self
            .shared
            .resolve_current_session(context.session_id.as_deref());
        CURRENT_ENTRY.set(Some(context.entry));
        CURRENT_SESSION.with(|cell| *cell.borrow_mut() = cur_sid);
        CURRENT_IS_PRIMARY.set(is_primary);
        let _scope = traced.as_ref().map(trace::JobScope::enter);
        let job_trace = traced.map(|job| (job.seq, job.catalog));
        let (engine, shared) = (&mut self.engine, &self.shared);
        let descriptor = shared.descriptor;
        let is_query = descriptor
            .commands
            .get(invocation.command)
            .is_some_and(|spec| spec.is_query());
        if is_query && !self.poisoned {
            let answer = QueryAnswer {
                reply: Some(reply),
                shared: Arc::clone(shared),
                command: invocation.command,
                cancellation,
                trace: job_trace,
            };
            if let Err(error) = validate(descriptor, &invocation) {
                answer.send(Err(error));
            } else if answer.is_cancelled() {
                // Superseded while queued: the provider never starts.
                drop(answer);
            } else {
                let started = job_trace.map(|_| trace::now_ns());
                let panic_err =
                    catch_unwind(AssertUnwindSafe(|| engine.query(&invocation, answer))).err();
                if let Some(started) = started {
                    trace::job_record(
                        trace::kind::QUERY_START,
                        started,
                        invocation.command as u32,
                        0,
                        0,
                        0,
                    );
                }
                if let Some(payload) = panic_err {
                    // The answer was dropped while unwinding and reported the failure.
                    self.poisoned = true;
                    let cmd_id = descriptor
                        .commands
                        .get(invocation.command)
                        .map(|spec| spec.id.as_str())
                        .unwrap_or("unknown");
                    logs::record(
                        logs::Level::Error,
                        logs::Source::Panic,
                        "bern.host",
                        format!(
                            "query `{cmd_id}` panicked: {}",
                            panic_payload_text(payload.as_ref())
                        ),
                    );
                }
            }
            return true;
        }
        let poisoned = &mut self.poisoned;
        let started = job_trace.map(|_| trace::now_ns());
        let result = if *poisoned {
            Err(CommandError::new(
                "engine_failed",
                "the engine stopped accepting commands after an internal failure",
            ))
        } else {
            match validate(descriptor, &invocation) {
                Err(error) => Err(error),
                Ok(()) => match catch_unwind(AssertUnwindSafe(|| engine.invoke(&invocation))) {
                    Ok(result) => {
                        let checked = result.and_then(|value| {
                            let spec = &descriptor.commands[invocation.command];
                            value
                                .check(&spec.result, &descriptor.types)
                                .map_err(|error| {
                                    CommandError::new(
                                        "invalid_result",
                                        format!(
                                            "`{}` returned an invalid result: {error}",
                                            spec.id
                                        ),
                                    )
                                })?;
                            Ok(value)
                        });
                        if let Err(ref error) = checked {
                            let spec = &descriptor.commands[invocation.command];
                            logs::record(
                                logs::Level::Warn,
                                logs::Source::Runtime,
                                "bern.command",
                                format!("{} failed ({}): {}", spec.id, error.code, error.message),
                            );
                        }
                        checked
                    }
                    Err(payload) => {
                        *poisoned = true;
                        let cmd_id = descriptor
                            .commands
                            .get(invocation.command)
                            .map(|spec| spec.id.as_str())
                            .unwrap_or("unknown");
                        logs::record(
                            logs::Level::Error,
                            logs::Source::Panic,
                            "bern.host",
                            format!(
                                "command `{cmd_id}` panicked: {}",
                                panic_payload_text(payload.as_ref())
                            ),
                        );
                        Err(CommandError::new("engine_failed", "the command panicked"))
                    }
                },
            }
        };
        if let Some(started) = started {
            trace::job_record(
                trace::kind::EXEC,
                started,
                invocation.command as u32,
                result.is_ok() as u64,
                0,
                0,
            );
        }
        let published = !shared.state.lock().expect("state lock").base.is_empty();
        let revision = if *poisoned {
            shared.state.lock().expect("state lock").revision
        } else if shared.has_per_session {
            let dirty_sessions = engine.take_dirty_sessions();
            let invoked = if published {
                engine.invoked_fields()
            } else {
                None
            };
            publish_scoped_invoke(
                shared,
                &*engine,
                effective_session.as_deref(),
                invoked,
                dirty_sessions,
            )
        } else if job_trace.is_some() {
            if published {
                let started = trace::now_ns();
                match engine.invoked_fields() {
                    Some(fields) => publish_fields_traced(shared, started, fields),
                    None => publish_traced(shared, &*engine),
                }
            } else {
                publish_traced(shared, &*engine)
            }
        } else if published && let Some(fields) = engine.invoked_fields() {
            publish_fields(shared, fields)
        } else {
            publish(shared, engine.snapshot())
        };
        reply(CommandOutcome {
            status: CommandStatus::Completed,
            revision,
            result,
        });
        true
    }
}

/// Diff the new snapshot, bump the revision and notify listeners once.
fn publish(shared: &Shared, next: Vec<Value>) -> u64 {
    publish_with(shared, next, |_, previous, value| previous != Some(value)).0
}

/// Publish these fields, the others staying as they are.
fn publish_fields(shared: &Shared, fields: Vec<(usize, Value)>) -> u64 {
    if fields.is_empty() {
        return shared.state.lock().expect("state lock").revision;
    }
    publish_fields_with(shared, fields, |_, previous, value| previous != Some(value)).0
}

/// `publish_fields` for a traced job: only compares and publishes the fields
/// returned by `invoked_fields()`. An empty slice returns early with zero
/// allocations and zero field comparisons.
fn publish_fields_traced(shared: &Shared, started: u64, fields: Vec<(usize, Value)>) -> u64 {
    if fields.is_empty() {
        let revision = shared.state.lock().expect("state lock").revision;
        trace::job_record(trace::kind::PUBLISH, started, 0, 0, 0, 0);
        return revision;
    }
    trace::job_record(trace::kind::SNAPSHOT, started, 0, 0, 0, 0);
    let (revision, changed) = publish_fields_with(shared, fields, |index, previous, value| {
        let compared = trace::now_ns();
        let differs = previous != Some(value);
        trace::job_record(
            trace::kind::COMPARE_FIELD,
            compared,
            index as u32,
            differs as u64,
            0,
            0,
        );
        differs
    });
    let created = if changed { revision } else { 0 };
    trace::job_record(trace::kind::PUBLISH, started, 0, created, 0, 0);
    revision
}

/// Publish a subset of fields: the revision afterwards, and whether it is new.
fn publish_fields_with(
    shared: &Shared,
    fields: Vec<(usize, Value)>,
    mut differs: impl FnMut(usize, Option<&Value>, &Value) -> bool,
) -> (u64, bool) {
    let update = {
        let mut state = shared.state.lock().expect("state lock");
        let mut changes = Vec::new();
        for (index, value) in fields {
            if let Some(previous) = state.base.get(index)
                && differs(index, Some(previous), &value)
            {
                state.base[index] = value.clone();
                changes.push((index, value));
            }
        }
        if changes.is_empty() {
            return (state.revision, false);
        }
        state.revision += 1;
        StateUpdate {
            revision: state.revision,
            changes,
        }
    };
    tell(shared, &update);
    (update.revision, true)
}

/// `publish` for a traced job: the snapshot, each field's comparison and
/// the whole publication, listeners included, are recorded.
fn publish_traced(shared: &Shared, engine: &impl EngineProtocol) -> u64 {
    let started = trace::now_ns();
    let next = engine.snapshot();
    trace::job_record(trace::kind::SNAPSHOT, started, 0, 0, 0, 0);
    let (revision, changed) = publish_with(shared, next, |index, previous, value| {
        let compared = trace::now_ns();
        let differs = previous != Some(value);
        trace::job_record(
            trace::kind::COMPARE_FIELD,
            compared,
            index as u32,
            differs as u64,
            0,
            0,
        );
        differs
    });
    let created = if changed { revision } else { 0 };
    trace::job_record(trace::kind::PUBLISH, started, 0, created, 0, 0);
    revision
}

/// Publish `next`: the revision afterwards, and whether it is new.
fn publish_with(
    shared: &Shared,
    next: Vec<Value>,
    mut differs: impl FnMut(usize, Option<&Value>, &Value) -> bool,
) -> (u64, bool) {
    let update = {
        let mut state = shared.state.lock().expect("state lock");
        let changes: Vec<(usize, Value)> = next
            .iter()
            .enumerate()
            .filter(|(index, value)| differs(*index, state.base.get(*index), value))
            .map(|(index, value)| (index, value.clone()))
            .collect();
        if changes.is_empty() {
            return (state.revision, false);
        }
        state.revision += 1;
        state.base = next;
        StateUpdate {
            revision: state.revision,
            changes,
        }
    };
    tell(shared, &update);
    (update.revision, true)
}

fn publish_scoped_invoke(
    shared: &Shared,
    engine: &impl EngineProtocol,
    invoking_session: Option<&str>,
    invoked_fields: Option<Vec<(usize, Value)>>,
    dirty_sessions: Option<Vec<String>>,
) -> u64 {
    let descriptor = shared.descriptor;
    let dirty_indices: Option<Vec<usize>> = invoked_fields
        .as_ref()
        .map(|fields| fields.iter().map(|(idx, _)| *idx).collect());
    let base_candidates: Vec<(usize, Value)> = match invoked_fields {
        Some(fields) => fields,
        None => engine.snapshot().into_iter().enumerate().collect(),
    };

    let active_sessions: Vec<String> = {
        let state = shared.state.lock().expect("state lock");
        let mut set: BTreeSet<String> = BTreeSet::new();
        if let Some(sid) = invoking_session {
            set.insert(sid.to_string());
        }
        match dirty_sessions {
            None => {
                for sid in state.sessions.keys() {
                    set.insert(sid.clone());
                }
            }
            Some(ids) => {
                for sid in ids {
                    if let Some(eff) = shared.effective_session(Some(&sid))
                        && state.sessions.contains_key(&eff)
                    {
                        set.insert(eff);
                    }
                }
            }
        }
        set.into_iter().collect()
    };

    let mut session_snapshots: BTreeMap<String, Vec<(usize, Value)>> = BTreeMap::new();
    for sid in active_sessions {
        let fields = engine.snapshot_session_fields(&sid, dirty_indices.as_deref());
        session_snapshots.insert(sid, fields);
    }

    commit_scoped(shared, descriptor, base_candidates, session_snapshots)
}

fn publish_scoped_wake(
    shared: &Shared,
    engine: &impl EngineProtocol,
    woken_fields: Option<Vec<(usize, Value)>>,
    quiet: bool,
    dirty_sessions: Option<Vec<String>>,
) -> u64 {
    let descriptor = shared.descriptor;
    let dirty_indices: Option<Vec<usize>> = if quiet {
        None
    } else {
        woken_fields
            .as_ref()
            .map(|fields| fields.iter().map(|(idx, _)| *idx).collect())
    };
    let base_candidates: Vec<(usize, Value)> = match woken_fields {
        Some(fields) => fields,
        None => engine.snapshot().into_iter().enumerate().collect(),
    };

    let active_sessions: Vec<String> = {
        let state = shared.state.lock().expect("state lock");
        match dirty_sessions {
            None => state.sessions.keys().cloned().collect(),
            Some(ids) => ids
                .into_iter()
                .filter_map(|sid| {
                    let eff = shared.effective_session(Some(&sid))?;
                    state.sessions.contains_key(&eff).then_some(eff)
                })
                .collect(),
        }
    };

    let mut session_snapshots: BTreeMap<String, Vec<(usize, Value)>> = BTreeMap::new();
    for sid in active_sessions {
        let fields = if quiet {
            engine.snapshot_session_stream_fields(&sid)
        } else {
            engine.snapshot_session_fields(&sid, dirty_indices.as_deref())
        };
        session_snapshots.insert(sid, fields);
    }

    commit_scoped(shared, descriptor, base_candidates, session_snapshots)
}

fn commit_scoped(
    shared: &Shared,
    descriptor: &ProtocolDescriptor,
    base_candidates: Vec<(usize, Value)>,
    session_snapshots: BTreeMap<String, Vec<(usize, Value)>>,
) -> u64 {
    let mut shared_changes: Vec<(usize, Value)> = Vec::new();
    let mut primary_changes: Vec<(usize, Value)> = Vec::new();
    let mut per_session_changes: BTreeMap<String, Vec<(usize, Value)>> = BTreeMap::new();

    let revision = {
        let mut state = shared.state.lock().expect("state lock");
        // Diff non-primary sessions first while `state.base` still holds the
        // pre-update values for any uncached `#[per_session]` fields.
        let HostState { base, sessions, .. } = &mut *state;
        for (sid, fields) in session_snapshots {
            let entry = sessions.entry(sid.clone()).or_default();
            let mut changes = Vec::new();
            for (index, value) in fields {
                if !descriptor
                    .state
                    .get(index)
                    .is_some_and(|field| field.per_session)
                {
                    continue;
                }
                let prev = entry.get(&index).or_else(|| base.get(index));
                if prev != Some(&value) {
                    entry.insert(index, value.clone());
                    changes.push((index, value));
                }
            }
            if !changes.is_empty() {
                per_session_changes.insert(sid, changes);
            }
        }

        for (index, value) in base_candidates {
            let Some(field) = descriptor.state.get(index) else {
                continue;
            };
            if let Some(previous) = state.base.get(index)
                && previous != &value
            {
                state.base[index] = value.clone();
                if field.per_session {
                    primary_changes.push((index, value));
                } else {
                    shared_changes.push((index, value));
                }
            }
        }

        if shared_changes.is_empty() && primary_changes.is_empty() && per_session_changes.is_empty()
        {
            return state.revision;
        }
        state.revision += 1;
        state.revision
    };

    tell_scoped(
        shared,
        revision,
        &shared_changes,
        &primary_changes,
        &per_session_changes,
    );
    revision
}

fn tell_scoped(
    shared: &Shared,
    revision: u64,
    shared_changes: &[(usize, Value)],
    primary_changes: &[(usize, Value)],
    per_session_changes: &BTreeMap<String, Vec<(usize, Value)>>,
) {
    let listeners: Vec<(Option<String>, Listener)> = shared
        .listeners
        .lock()
        .expect("listener lock")
        .iter()
        .map(|entry| (entry.session_id.clone(), Arc::clone(&entry.listener)))
        .collect();
    for (session_id, listener) in listeners {
        let effective = shared.effective_session(session_id.as_deref());
        let scoped: &[(usize, Value)] = match effective {
            None => primary_changes,
            Some(ref sid) => per_session_changes
                .get(sid)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        };
        if shared_changes.is_empty() && scoped.is_empty() {
            continue;
        }
        let mut changes = Vec::with_capacity(shared_changes.len() + scoped.len());
        changes.extend_from_slice(shared_changes);
        changes.extend_from_slice(scoped);
        changes.sort_by_key(|(idx, _)| *idx);
        let update = StateUpdate { revision, changes };
        listener(&update);
    }
}

fn tell(shared: &Shared, update: &StateUpdate) {
    let listeners: Vec<Listener> = shared
        .listeners
        .lock()
        .expect("listener lock")
        .iter()
        .map(|entry| Arc::clone(&entry.listener))
        .collect();
    for listener in listeners {
        listener(update);
    }
}

#[cfg(test)]
mod tests;
