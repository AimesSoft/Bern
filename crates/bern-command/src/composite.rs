//! An application engine made of its shell and its modules.
//!
//! Every part is the engine its own protocol macro adapted, with its own
//! catalog. [`Composite`] presents them as one engine: one catalog from
//! [`bern_protocol::compose`], commands routed to the part that declares
//! them, and one state snapshot in which each module's state is a record.
//!
//! An optional module runs only while it is switched on: switching it off
//! drops its engine, and switching it on creates a new one. While it is
//! off its commands answer `module_disabled` and its state reads as the
//! default values.

use crate::outbox::{self, Pending};
use crate::{EngineProtocol, QueryAnswer};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};

/// How many commands one command may set off through calls and events
/// before the rest are dropped as a loop.
const FOLLOW_UP_LIMIT: usize = 10_000;
use bern_protocol::{
    CommandError, DescriptorError, Invocation, ModulePart, ProtocolDescriptor, Value,
    command_offsets, compose, state_offsets,
};

/// How the application runs one of its modules.
pub struct ModuleEngine {
    /// The module's catalog, so an optional module that is off never needs
    /// an engine.
    pub descriptor: &'static ProtocolDescriptor,
    /// Creates the module's engine; called again each time an optional
    /// module is switched on.
    pub start: Box<dyn Fn() -> Box<dyn EngineProtocol> + Send>,
    /// Whether the module can be switched off.
    pub optional: bool,
    /// Whether an optional module runs when the application saved no
    /// choice.
    pub enabled: bool,
    /// Ids of the modules this one depends on.
    pub depends: Vec<String>,
}

/// A running module's engine, shared so a module depending on it can read
/// its state while it handles a command.
type Running = Arc<Mutex<Box<dyn EngineProtocol>>>;

fn running(engine: Box<dyn EngineProtocol>) -> Running {
    Arc::new(Mutex::new(engine))
}

fn lock(engine: &Running) -> MutexGuard<'_, Box<dyn EngineProtocol>> {
    engine
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

struct Module {
    id: String,
    descriptor: &'static ProtocolDescriptor,
    entry: ModuleEngine,
    engine: Option<Running>,
    /// Default values of its fields while it is switched off.
    idle: Vec<Value>,
}

pub struct Composite {
    descriptor: &'static ProtocolDescriptor,
    shell: Box<dyn EngineProtocol>,
    modules: Vec<Module>,
    /// Where each part's commands start: the shell, then every module.
    offsets: Vec<usize>,
    /// Where each part's state fields start: the shell, then every module.
    state_offsets: Vec<usize>,
    /// Index of `modules.set_enabled`, when some module is optional.
    switch: Option<usize>,
    /// `namespace.event` to the commands answering it, in catalog order.
    subscribers: BTreeMap<String, Vec<usize>>,
    /// The last wake ran commands, which can change any part.
    followed: bool,
    /// Parts touched during the current `invoke` (`0` = shell, `1..=N` = modules).
    touched: BTreeSet<usize>,
    /// Optional modules were switched on or off during the current `invoke`.
    switched: bool,
    /// Open UI/WebUI sessions (session_id -> is_primary) so newly enabled
    /// optional modules are notified with the right session context.
    open_sessions: BTreeMap<String, bool>,
}

impl Composite {
    /// Compose `shell` and `modules`, in the order the application lists
    /// its modules. Fails when the catalogs cannot form one application.
    pub fn new(
        shell: Box<dyn EngineProtocol>,
        modules: Vec<ModuleEngine>,
    ) -> Result<Self, DescriptorError> {
        let module_parts: Vec<ModulePart<'_>> = modules
            .iter()
            .map(|entry| ModulePart {
                descriptor: entry.descriptor,
                optional: entry.optional,
            })
            .collect();
        let composed = compose(shell.descriptor(), &module_parts)?;
        let offsets = command_offsets(shell.descriptor(), &module_parts);
        let state_offsets = state_offsets(shell.descriptor(), &module_parts);
        let switch = modules
            .iter()
            .any(|entry| entry.optional)
            .then(|| composed.commands.len() - 1);
        // One composite exists per engine instance, usually one per process.
        let descriptor: &'static ProtocolDescriptor = Box::leak(Box::new(composed));
        let saved = shell.initial_modules();
        let mut parts = Vec::new();
        for entry in modules {
            let id = entry.descriptor.namespace.clone();
            let idle = entry
                .descriptor
                .state
                .iter()
                .map(|field| Value::default_for(&field.ty, &descriptor.types))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|error| DescriptorError(error.message))?;
            let running = !entry.optional
                || saved
                    .as_ref()
                    .map_or(entry.enabled, |saved| saved.contains(&id));
            parts.push(Module {
                id,
                descriptor: entry.descriptor,
                engine: running.then(|| self::running((entry.start)())),
                entry,
                idle,
            });
        }
        let mut subscribers: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (index, command) in descriptor.commands.iter().enumerate() {
            if let Some(event) = &command.on {
                subscribers.entry(event.clone()).or_default().push(index);
            }
        }
        let mut composite = Self {
            descriptor,
            shell,
            modules: parts,
            offsets,
            state_offsets,
            switch,
            subscribers,
            followed: false,
            touched: BTreeSet::new(),
            switched: false,
            open_sessions: BTreeMap::new(),
        };
        // A running module's dependencies run too.
        let running: Vec<String> = composite
            .modules
            .iter()
            .filter(|module| module.engine.is_some())
            .map(|module| module.id.clone())
            .collect();
        for id in running {
            composite.switch_on(&id, &mut Vec::new());
        }
        Ok(composite)
    }

    /// The part declaring `command` (0 for the shell, then modules from 1)
    /// and the command's index in its catalog.
    fn route(&self, command: usize) -> Option<(usize, usize)> {
        let part = self.offsets.iter().rposition(|offset| *offset <= command)?;
        let local = command - self.offsets[part];
        let count = match part {
            0 => self.shell.descriptor().commands.len(),
            module => self.modules[module - 1].descriptor.commands.len(),
        };
        (local < count).then_some((part, local))
    }

    /// The states a part may read while it handles a command: the shell
    /// reads every running module, a module the running modules it
    /// depends on. Each is taken only if the part asks for it.
    fn readable(&self, part: usize) -> BTreeMap<String, outbox::Reader> {
        let allowed = |module: &Module| match part {
            0 => true,
            part => self.modules[part - 1].entry.depends.contains(&module.id),
        };
        self.modules
            .iter()
            .filter(|module| allowed(module))
            .filter_map(|module| {
                let engine = Arc::clone(module.engine.as_ref()?);
                let read: outbox::Reader = Rc::new(move || {
                    let sid = (!crate::current_is_primary_session())
                        .then(crate::current_session)
                        .flatten();
                    crate::trace::suppress_snapshot_fields(|| {
                        lock(&engine).snapshot_for(sid.as_deref())
                    })
                });
                Some((module.id.clone(), read))
            })
            .collect()
    }

    /// Run one command and collect what it sent.
    fn run(
        &mut self,
        command: usize,
        params: &[Value],
    ) -> (Result<Value, CommandError>, Vec<Pending>) {
        if Some(command) == self.switch {
            let (Some(Value::Text(id)), Some(Value::Bool(enabled))) =
                (params.first(), params.get(1))
            else {
                return (
                    Err(CommandError::new(
                        "invalid_params",
                        "expected an id and a bool",
                    )),
                    Vec::new(),
                );
            };
            let id = id.clone();
            self.switched = true;
            self.touched.insert(0);
            let result = self.set_enabled(&id, *enabled);
            // The shell's lifecycle callback can notify other modules.
            return (result, outbox::take());
        }
        let Some((part, local)) = self.route(command) else {
            return (Err(unknown()), Vec::new());
        };
        self.touched.insert(part);
        let local = Invocation {
            command: local,
            params: params.to_vec(),
        };
        outbox::begin(self.readable(part));
        let result = if part == 0 {
            self.shell.invoke(&local)
        } else {
            let module = &mut self.modules[part - 1];
            match &module.engine {
                Some(engine) => lock(engine).invoke(&local),
                None => Err(disabled(&module.id)),
            }
        };
        (result, outbox::take())
    }

    /// The commands a pending call or event runs, with their parameters.
    fn resolve(&self, pending: Pending) -> Vec<(usize, Vec<Value>)> {
        match pending {
            Pending::Call {
                namespace,
                command,
                params,
            } => {
                if namespace == "modules" && command == 0 {
                    return self
                        .switch
                        .map(|switch| vec![(switch, params)])
                        .unwrap_or_default();
                }
                let part = if namespace == self.shell.descriptor().namespace {
                    Some(0)
                } else {
                    self.position(&namespace).map(|index| index + 1)
                };
                part.map(|part| vec![(self.offsets[part] + command, params)])
                    .unwrap_or_default()
            }
            Pending::Event {
                namespace,
                event,
                params,
            } => self
                .subscribers
                .get(&format!("{namespace}.{event}"))
                .map(|commands| {
                    commands
                        .iter()
                        // An event never reaches a module that is off.
                        .filter(|command| match self.route(**command) {
                            Some((0, _)) => true,
                            Some((part, _)) => self.modules[part - 1].engine.is_some(),
                            None => false,
                        })
                        .map(|command| (*command, params.clone()))
                        .collect()
                })
                .unwrap_or_default(),
        }
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.modules.iter().position(|module| module.id == id)
    }

    /// Run `id` and every module it depends on, adding those it started to
    /// `changed`.
    fn switch_on(&mut self, id: &str, changed: &mut Vec<String>) {
        let Some(index) = self.position(id) else {
            return;
        };
        for dependency in self.modules[index].entry.depends.clone() {
            self.switch_on(&dependency, changed);
        }
        let module = &mut self.modules[index];
        if module.engine.is_none() {
            module.engine = Some(running((module.entry.start)()));
            changed.push(module.id.clone());
        }
    }

    /// Stop `id` and every module depending on it, adding those it stopped
    /// to `changed`.
    fn switch_off(&mut self, id: &str, changed: &mut Vec<String>) {
        let dependents: Vec<String> = self
            .modules
            .iter()
            .filter(|module| {
                module
                    .entry
                    .depends
                    .iter()
                    .any(|dependency| dependency == id)
            })
            .map(|module| module.id.clone())
            .collect();
        for dependent in dependents {
            self.switch_off(&dependent, changed);
        }
        if let Some(index) = self.position(id) {
            let module = &mut self.modules[index];
            if module.entry.optional && module.engine.take().is_some() {
                changed.push(module.id.clone());
            }
        }
    }

    fn set_enabled(&mut self, id: &str, enabled: bool) -> Result<Value, CommandError> {
        let Some(index) = self.position(id) else {
            return Err(CommandError::new(
                "unknown_module",
                format!("`{id}` is not a module of this application"),
            ));
        };
        if !self.modules[index].entry.optional {
            return Err(CommandError::new(
                "not_optional",
                format!("module `{id}` always runs"),
            ));
        }
        let mut changed = Vec::new();
        if enabled {
            self.switch_on(id, &mut changed);
            // A module started now is woken once, as every engine is when
            // the host starts, so the work it needs from the beginning
            // starts there; what it sends runs after this command.
            for started in &changed {
                let Some(index) = self.position(started) else {
                    continue;
                };
                outbox::begin(self.readable(index + 1));
                if let Some(engine) = &self.modules[index].engine {
                    let mut engine = lock(engine);
                    for (sid, &is_primary) in &self.open_sessions {
                        crate::with_session_context(Some(sid.clone()), is_primary, || {
                            engine.session_opened(sid);
                        });
                    }
                    crate::with_session_context(None, false, || {
                        engine.wake();
                    });
                }
            }
        } else {
            self.switch_off(id, &mut changed);
        }
        // Report in the application's module order.
        let changed: Vec<String> = self
            .modules
            .iter()
            .map(|module| module.id.clone())
            .filter(|id| changed.contains(id))
            .collect();
        if !changed.is_empty() {
            let running: Vec<String> = self
                .modules
                .iter()
                .filter(|module| module.entry.optional && module.engine.is_some())
                .map(|module| module.id.clone())
                .collect();
            outbox::begin(self.readable(0));
            self.shell.modules_changed(&running);
        }
        Ok(Value::List(changed.into_iter().map(Value::Text).collect()))
    }
}

fn unknown() -> CommandError {
    CommandError::new("unknown_command", "unknown command index")
}

fn disabled(id: &str) -> CommandError {
    CommandError::new(
        "module_disabled",
        format!("module `{id}` is switched off; switch it on with `modules.set_enabled`"),
    )
}

impl Composite {
    /// Run what `origin` sent, in order; what that sends runs after it.
    fn follow(&mut self, sent: Vec<Pending>, origin: &str) {
        let mut queue: VecDeque<Pending> = sent.into();
        let mut steps = 0;
        while let Some(pending) = queue.pop_front() {
            for (command, params) in self.resolve(pending) {
                steps += 1;
                if steps > FOLLOW_UP_LIMIT {
                    eprintln!(
                        "bern: `{origin}` set off more than {FOLLOW_UP_LIMIT} commands through calls and events; the rest are dropped"
                    );
                    return;
                }
                let (outcome, more) =
                    crate::trace::module_call(command, || self.run(command, &params));
                if let Err(error) = outcome {
                    eprintln!(
                        "bern: `{}`, set off by `{origin}`, failed: {}: {}",
                        self.descriptor.commands[command].id, error.code, error.message
                    );
                }
                queue.extend(more);
            }
        }
    }
}

impl EngineProtocol for Composite {
    fn descriptor(&self) -> &'static ProtocolDescriptor {
        self.descriptor
    }

    fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
        self.touched.clear();
        self.switched = false;
        let (result, sent) = self.run(invocation.command, &invocation.params);
        let result = Ok(result?);
        let origin = self.descriptor.commands[invocation.command].id.clone();
        self.follow(sent, &origin);
        result
    }

    fn invoked_fields(&mut self) -> Option<Vec<(usize, Value)>> {
        if std::mem::take(&mut self.switched) {
            self.touched.clear();
            return None;
        }
        let touched = std::mem::take(&mut self.touched);
        let mut fields = Vec::new();
        for part in touched {
            if part == 0 {
                match self.shell.invoked_fields() {
                    Some(invoked) => fields.extend(invoked),
                    None => fields.extend(self.shell.snapshot().into_iter().enumerate()),
                }
            } else if let Some(module) = self.modules.get(part - 1) {
                let offset = self.state_offsets[part];
                match &module.engine {
                    Some(engine) => {
                        let mut engine = lock(engine);
                        crate::trace::with_snapshot_offset(offset, || {
                            match engine.invoked_fields() {
                                Some(invoked) => {
                                    fields
                                        .extend(invoked.into_iter().map(|(f, v)| (offset + f, v)));
                                }
                                None => {
                                    fields.extend(
                                        engine
                                            .snapshot()
                                            .into_iter()
                                            .enumerate()
                                            .map(|(f, v)| (offset + f, v)),
                                    );
                                }
                            }
                        });
                    }
                    None => {
                        fields.extend(
                            module
                                .idle
                                .iter()
                                .cloned()
                                .enumerate()
                                .map(|(f, v)| (offset + f, v)),
                        );
                    }
                }
            }
        }
        Some(fields)
    }

    /// Every part takes in what its background work left; what they send
    /// runs afterwards, as after a command.
    fn wake(&mut self) {
        outbox::begin(self.readable(0));
        self.shell.wake();
        let mut sent = outbox::take();
        for part in 1..=self.modules.len() {
            if self.modules[part - 1].engine.is_none() {
                continue;
            }
            outbox::begin(self.readable(part));
            if let Some(engine) = &self.modules[part - 1].engine {
                lock(engine).wake();
            }
            sent.extend(outbox::take());
        }
        // What they sent can change any part.
        self.followed = !sent.is_empty();
        self.follow(sent, "wake");
    }

    /// The shell, and the modules that took something in. Only commands
    /// change the rest.
    fn woken_fields(&mut self) -> Option<Vec<(usize, Value)>> {
        if std::mem::take(&mut self.followed) {
            return None;
        }
        let mut fields: Vec<(usize, Value)> = match self.shell.woken_fields() {
            Some(woken) => woken,
            None if self.shell.quiet() => Vec::new(),
            None => self.shell.snapshot().into_iter().enumerate().collect(),
        };
        for (index, module) in self.modules.iter().enumerate() {
            let Some(engine) = &module.engine else {
                continue;
            };
            let offset = self.state_offsets[index + 1];
            let mut engine = lock(engine);
            crate::trace::with_snapshot_offset(offset, || match engine.woken_fields() {
                Some(woken) => {
                    fields.extend(woken.into_iter().map(|(f, v)| (offset + f, v)));
                }
                None if engine.quiet() => {}
                None => {
                    fields.extend(
                        engine
                            .snapshot()
                            .into_iter()
                            .enumerate()
                            .map(|(f, v)| (offset + f, v)),
                    );
                }
            });
        }
        Some(fields)
    }

    fn query(&self, invocation: &Invocation, answer: QueryAnswer) {
        let Some((part, command)) = self.route(invocation.command) else {
            return answer.send(Err(unknown()));
        };
        let local = Invocation {
            command,
            params: invocation.params.clone(),
        };
        if part == 0 {
            return self.shell.query(&local, answer);
        }
        let module = &self.modules[part - 1];
        match &module.engine {
            Some(engine) => lock(engine).query(&local, answer),
            None => answer.send(Err(disabled(&module.id))),
        }
    }

    fn snapshot(&self) -> Vec<Value> {
        self.snapshot_for(None)
    }

    fn snapshot_for(&self, session_id: Option<&str>) -> Vec<Value> {
        let mut state = self.shell.snapshot_for(session_id);
        for (index, module) in self.modules.iter().enumerate() {
            let offset = self.state_offsets[index + 1];
            let values = match &module.engine {
                Some(engine) => crate::trace::with_snapshot_offset(offset, || {
                    lock(engine).snapshot_for(session_id)
                }),
                None => module.idle.clone(),
            };
            state.extend(values);
        }
        if self.switch.is_some() {
            for module in &self.modules {
                if module.entry.optional {
                    state.push(Value::Bool(module.engine.is_some()));
                }
            }
        }
        state
    }

    fn snapshot_session_fields(
        &self,
        session_id: &str,
        indices: Option<&[usize]>,
    ) -> Vec<(usize, Value)> {
        let mut out = Vec::new();
        let shell_len = self.shell.descriptor().state.len();
        let shell_filter: Option<Vec<usize>> =
            indices.map(|list| list.iter().copied().filter(|&i| i < shell_len).collect());
        if shell_filter.as_ref().is_none_or(|f| !f.is_empty()) {
            out.extend(
                self.shell
                    .snapshot_session_fields(session_id, shell_filter.as_deref()),
            );
        }
        for (index, module) in self.modules.iter().enumerate() {
            let offset = self.state_offsets[index + 1];
            let len = module.descriptor.state.len();
            let local_filter: Option<Vec<usize>> = indices.map(|list| {
                list.iter()
                    .copied()
                    .filter(|&i| i >= offset && i < offset + len)
                    .map(|i| i - offset)
                    .collect()
            });
            if local_filter.as_ref().is_some_and(Vec::is_empty) {
                continue;
            }
            match &module.engine {
                Some(engine) => {
                    let fields = crate::trace::with_snapshot_offset(offset, || {
                        lock(engine).snapshot_session_fields(session_id, local_filter.as_deref())
                    });
                    out.extend(fields.into_iter().map(|(f, v)| (offset + f, v)));
                }
                None => {
                    for (f, field) in module.descriptor.state.iter().enumerate() {
                        if field.per_session
                            && local_filter
                                .as_ref()
                                .is_none_or(|filter| filter.contains(&f))
                            && let Some(value) = module.idle.get(f)
                        {
                            out.push((offset + f, value.clone()));
                        }
                    }
                }
            }
        }
        out
    }

    fn snapshot_session_stream_fields(&self, session_id: &str) -> Vec<(usize, Value)> {
        let mut out = self.shell.snapshot_session_stream_fields(session_id);
        for (index, module) in self.modules.iter().enumerate() {
            let Some(engine) = &module.engine else {
                continue;
            };
            let offset = self.state_offsets[index + 1];
            let fields = crate::trace::with_snapshot_offset(offset, || {
                lock(engine).snapshot_session_stream_fields(session_id)
            });
            out.extend(fields.into_iter().map(|(f, v)| (offset + f, v)));
        }
        out
    }

    fn session_opened(&mut self, session_id: &str) {
        self.open_sessions
            .insert(session_id.to_string(), crate::current_is_primary_session());
        self.shell.session_opened(session_id);
        for module in &self.modules {
            if let Some(engine) = &module.engine {
                lock(engine).session_opened(session_id);
            }
        }
    }

    fn session_closed(&mut self, session_id: &str) {
        self.open_sessions.remove(session_id);
        self.shell.session_closed(session_id);
        for module in &self.modules {
            if let Some(engine) = &module.engine {
                lock(engine).session_closed(session_id);
            }
        }
    }

    fn take_dirty_sessions(&mut self) -> Option<Vec<String>> {
        // Drain every part's dirty-session list so none stays stale even when
        // another part asks for a full diff (`None`).
        let mut all_tracked = true;
        let mut combined: BTreeSet<String> = BTreeSet::new();
        match self.shell.take_dirty_sessions() {
            Some(ids) => combined.extend(ids),
            None => all_tracked = false,
        }
        for module in &self.modules {
            let Some(engine) = &module.engine else {
                continue;
            };
            match lock(engine).take_dirty_sessions() {
                Some(ids) => combined.extend(ids),
                None => all_tracked = false,
            }
        }
        all_tracked.then(|| combined.into_iter().collect())
    }
}
