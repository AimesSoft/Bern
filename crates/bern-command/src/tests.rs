use super::*;
use bern_protocol::{
    CommandPolicy, CommandSpec, DESCRIPTOR_VERSION, ExternalNames, OperationKind, ParamSpec, Scope,
    StateField, Type, TypeTable,
};
use std::sync::OnceLock;

fn descriptor() -> &'static ProtocolDescriptor {
    static DESCRIPTOR: OnceLock<ProtocolDescriptor> = OnceLock::new();
    DESCRIPTOR.get_or_init(|| {
        let command = |name: &str, params: Vec<ParamSpec>| CommandSpec {
            id: format!("counter.{name}"),
            name: name.into(),
            doc: String::new(),
            kind: OperationKind::Command,
            scope: Scope::Engine,
            params,
            result: Type::Unit,
            errors: vec![],
            policy: CommandPolicy::default(),
            external: ExternalNames::derive("counter", name),
            reads: vec![],
            on: None,
        };
        let descriptor = ProtocolDescriptor {
            modules: Vec::new(),
            events: Vec::new(),
            descriptor_version: DESCRIPTOR_VERSION,
            namespace: "counter".into(),
            version: 1,
            types: TypeTable::default(),
            state: vec![StateField {
                name: "value".into(),
                ty: Type::Int,
                doc: String::new(),
                content: false,
                stream: false,
                keyed: None,
                per_session: false,
            }],
            commands: vec![
                command(
                    "add",
                    vec![ParamSpec {
                        name: "amount".into(),
                        ty: Type::Int,
                        doc: String::new(),
                    }],
                ),
                command("noop", vec![]),
                command("explode", vec![]),
            ],
        };
        descriptor.validate().unwrap();
        descriptor
    })
}

struct Counter(i64);

impl EngineProtocol for Counter {
    fn descriptor(&self) -> &'static ProtocolDescriptor {
        descriptor()
    }
    fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
        match invocation.command {
            0 => {
                let Value::Int(amount) = invocation.params[0] else {
                    unreachable!()
                };
                self.0 = self
                    .0
                    .checked_add(amount)
                    .ok_or_else(|| CommandError::new("overflow", "counter overflow"))?;
                Ok(Value::Unit)
            }
            1 => Ok(Value::Unit),
            _ => panic!("boom"),
        }
    }
    fn snapshot(&self) -> Vec<Value> {
        vec![Value::Int(self.0)]
    }
}

fn context() -> CallContext {
    CallContext {
        entry: Entry::Test,
        request_id: "t".into(),
        session_id: None,
    }
}

#[test]
fn commands_update_state_with_monotonic_revisions() {
    let host = Host::start(Counter(0));
    let (sender, receiver) = std::sync::mpsc::channel();
    let _subscription = host.subscribe(move |update| {
        sender.send(update.clone()).unwrap();
    });
    let outcome = host.dispatch_blocking(
        Invocation {
            command: 0,
            params: vec![Value::Int(2)],
        },
        context(),
    );
    assert_eq!(outcome.result, Ok(Value::Unit));
    assert_eq!(outcome.revision, 1);
    let update = receiver.recv().unwrap();
    assert_eq!(update.revision, 1);
    assert_eq!(update.changes, vec![(0, Value::Int(2))]);
    // A command that changes nothing does not create a revision.
    let outcome = host.dispatch_blocking(
        Invocation {
            command: 1,
            params: vec![],
        },
        context(),
    );
    assert_eq!(outcome.revision, 1);
    assert_eq!(host.snapshot(), (1, vec![Value::Int(2)]));
}

#[test]
fn invalid_parameters_are_rejected_before_the_engine_runs() {
    let host = Host::start(Counter(0));
    let outcome = host.dispatch_blocking(
        Invocation {
            command: 0,
            params: vec![Value::Text("2".into())],
        },
        context(),
    );
    assert_eq!(outcome.result.unwrap_err().code, "invalid_params");
    let outcome = host.dispatch_blocking(
        Invocation {
            command: 0,
            params: vec![],
        },
        context(),
    );
    assert_eq!(outcome.result.unwrap_err().code, "invalid_params");
    assert_eq!(host.snapshot().1, vec![Value::Int(0)]);
}

#[test]
fn engine_errors_keep_state_and_panics_poison_the_engine() {
    let host = Host::start(Counter(i64::MAX));
    let outcome = host.dispatch_blocking(
        Invocation {
            command: 0,
            params: vec![Value::Int(1)],
        },
        context(),
    );
    assert_eq!(outcome.result.unwrap_err().code, "overflow");
    assert_eq!(host.snapshot().1, vec![Value::Int(i64::MAX)]);
    let outcome = host.dispatch_blocking(
        Invocation {
            command: 2,
            params: vec![],
        },
        context(),
    );
    assert_eq!(outcome.result.unwrap_err().code, "engine_failed");
    let outcome = host.dispatch_blocking(
        Invocation {
            command: 1,
            params: vec![],
        },
        context(),
    );
    assert_eq!(outcome.result.unwrap_err().code, "engine_failed");
}

#[test]
fn a_local_host_runs_jobs_on_the_calling_thread_in_order() {
    let host = Host::start_local(Counter(0));
    let add = |amount: i64| Invocation {
        command: 0,
        params: vec![Value::Int(amount)],
    };
    // A listener that dispatches again: the nested command waits until the
    // running one has finished and published.
    let seen = Arc::new(Mutex::new(Vec::new()));
    let nested = host.clone();
    let log = Arc::clone(&seen);
    let _subscription = host.subscribe(move |update| {
        log.lock().unwrap().push(update.revision);
        if update.revision == 1 {
            nested.dispatch(add(10), context(), |_| {});
        }
    });
    let replied = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&replied);
    host.dispatch(add(1), context(), move |outcome| {
        assert_eq!(outcome.revision, 1);
        flag.store(true, Ordering::SeqCst);
    });
    // Everything ran before `dispatch` returned.
    assert!(replied.load(Ordering::SeqCst));
    assert_eq!(*seen.lock().unwrap(), vec![1, 2]);
    assert_eq!(host.snapshot(), (2, vec![Value::Int(11)]));
    assert_eq!(
        host.dispatch_blocking(add(1), context()).result,
        Ok(Value::Unit)
    );
    host.stop();
    let outcome = host.dispatch_blocking(add(1), context());
    assert_eq!(outcome.result.unwrap_err().code, "engine_stopped");
    assert_eq!(host.snapshot().1, vec![Value::Int(12)]);
}

#[test]
fn dropping_a_subscription_stops_updates() {
    let host = Host::start(Counter(0));
    let (sender, receiver) = std::sync::mpsc::channel();
    let subscription = host.subscribe(move |update| {
        let _ = sender.send(update.revision);
    });
    drop(subscription);
    host.dispatch_blocking(
        Invocation {
            command: 0,
            params: vec![Value::Int(1)],
        },
        context(),
    );
    assert!(receiver.try_recv().is_err());
}

/// A counter with read-only queries whose answers the test releases.
mod queries {
    use super::*;
    use std::time::Duration;

    fn descriptor() -> &'static ProtocolDescriptor {
        static DESCRIPTOR: OnceLock<ProtocolDescriptor> = OnceLock::new();
        DESCRIPTOR.get_or_init(|| {
            let spec = |name: &str, kind: OperationKind, params: Vec<ParamSpec>| CommandSpec {
                id: format!("counter.{name}"),
                name: name.into(),
                doc: String::new(),
                kind,
                scope: Scope::Engine,
                params,
                result: if kind == OperationKind::Query {
                    Type::Int
                } else {
                    Type::Unit
                },
                errors: vec![],
                policy: CommandPolicy::default(),
                external: ExternalNames::derive("counter", name),
                reads: if kind == OperationKind::Query {
                    vec!["value".into()]
                } else {
                    vec![]
                },
                on: None,
            };
            let amount = || {
                vec![ParamSpec {
                    name: "amount".into(),
                    ty: Type::Int,
                    doc: String::new(),
                }]
            };
            let descriptor = ProtocolDescriptor {
                modules: Vec::new(),
                events: Vec::new(),
                descriptor_version: DESCRIPTOR_VERSION,
                namespace: "counter".into(),
                version: 1,
                types: TypeTable::default(),
                state: vec![StateField {
                    name: "value".into(),
                    ty: Type::Int,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                    per_session: false,
                }],
                commands: vec![
                    spec("add", OperationKind::Command, amount()),
                    // Answers `value + amount`; 0 answers at once, others wait
                    // until the test releases them.
                    spec("peek", OperationKind::Query, amount()),
                    spec("wrong", OperationKind::Query, vec![]),
                    spec("crash", OperationKind::Query, vec![]),
                ],
            };
            descriptor.validate().unwrap();
            descriptor
        })
    }

    type Parked = Arc<Mutex<Vec<(i64, QueryAnswer)>>>;

    struct Counter {
        value: i64,
        parked: Parked,
    }

    impl EngineProtocol for Counter {
        fn descriptor(&self) -> &'static ProtocolDescriptor {
            descriptor()
        }
        fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
            let Value::Int(amount) = invocation.params[0] else {
                unreachable!()
            };
            self.value += amount;
            Ok(Value::Unit)
        }
        fn query(&self, invocation: &Invocation, answer: QueryAnswer) {
            match invocation.command {
                1 => {
                    let Value::Int(amount) = invocation.params[0] else {
                        unreachable!()
                    };
                    if amount == 0 {
                        answer.send(Ok(Value::Int(self.value)));
                    } else {
                        self.parked
                            .lock()
                            .unwrap()
                            .push((self.value + amount, answer));
                    }
                }
                2 => answer.send(Ok(Value::Text("not an int".into()))),
                _ => panic!("boom"),
            }
        }
        fn snapshot(&self) -> Vec<Value> {
            vec![Value::Int(self.value)]
        }
    }

    fn start() -> (Host, Parked) {
        let parked = Parked::default();
        let host = Host::start(Counter {
            value: 0,
            parked: Arc::clone(&parked),
        });
        (host, parked)
    }

    fn call(command: usize, params: Vec<Value>) -> Invocation {
        Invocation { command, params }
    }

    fn wait_parked(parked: &Parked, count: usize) {
        for _ in 0..500 {
            if parked.lock().unwrap().len() >= count {
                return;
            }
            thread::sleep(Duration::from_millis(2));
        }
        panic!("the provider did not start");
    }

    #[test]
    fn queries_read_state_after_earlier_commands_without_changing_it() {
        let (host, _) = start();
        assert!(host.is_query(1) && !host.is_query(0));
        host.dispatch(call(0, vec![Value::Int(5)]), context(), |_| {});
        let outcome = host.dispatch_blocking(call(1, vec![Value::Int(0)]), context());
        assert_eq!(outcome.result, Ok(Value::Int(5)));
        assert_eq!(outcome.revision, 1);
        assert_eq!(host.snapshot(), (1, vec![Value::Int(5)]));
    }

    #[test]
    fn answers_arrive_later_from_another_thread_in_any_order() {
        let (host, parked) = start();
        let (sender, receiver) = channel();
        for amount in [1, 2] {
            let sender = sender.clone();
            host.dispatch(
                call(1, vec![Value::Int(amount)]),
                context(),
                move |outcome| {
                    sender.send(outcome.result).unwrap();
                },
            );
        }
        wait_parked(&parked, 2);
        // The engine keeps serving while both queries are pending.
        host.dispatch_blocking(call(0, vec![Value::Int(10)]), context());
        let mut answers = std::mem::take(&mut *parked.lock().unwrap());
        let (second, answer) = answers.pop().unwrap();
        thread::spawn(move || answer.send(Ok(Value::Int(second))))
            .join()
            .unwrap();
        assert_eq!(receiver.recv().unwrap(), Ok(Value::Int(2)));
        let (first, answer) = answers.pop().unwrap();
        answer.send(Ok(Value::Int(first)));
        assert_eq!(receiver.recv().unwrap(), Ok(Value::Int(1)));
    }

    #[test]
    fn cancelled_dropped_and_invalid_answers_fail_clearly() {
        let (host, parked) = start();
        let (sender, receiver) = channel();
        let cancellation = Cancellation::new();
        let reply = sender.clone();
        host.dispatch_cancellable(
            call(1, vec![Value::Int(1)]),
            context(),
            cancellation.clone(),
            move |outcome| reply.send(outcome.result).unwrap(),
        );
        wait_parked(&parked, 1);
        let (_, answer) = parked.lock().unwrap().pop().unwrap();
        assert!(!answer.is_cancelled());
        cancellation.cancel();
        assert!(answer.is_cancelled());
        // A provider that still answers is reported as cancelled.
        answer.send(Ok(Value::Int(1)));
        assert_eq!(receiver.recv().unwrap().unwrap_err().code, "cancelled");

        let reply = sender.clone();
        host.dispatch(call(1, vec![Value::Int(1)]), context(), move |outcome| {
            reply.send(outcome.result).unwrap()
        });
        wait_parked(&parked, 1);
        drop(parked.lock().unwrap().pop());
        assert_eq!(receiver.recv().unwrap().unwrap_err().code, "query_dropped");

        let outcome = host.dispatch_blocking(call(2, vec![]), context());
        assert_eq!(outcome.result.unwrap_err().code, "invalid_result");
        let outcome = host.dispatch_blocking(call(1, vec![Value::Text("x".into())]), context());
        assert_eq!(outcome.result.unwrap_err().code, "invalid_params");

        // A query that never answers times out and is cancelled.
        let outcome = host.query_blocking(
            call(1, vec![Value::Int(3)]),
            context(),
            Duration::from_millis(50),
        );
        assert_eq!(outcome.result.unwrap_err().code, "query_timeout");
        wait_parked(&parked, 1);
        assert!(parked.lock().unwrap()[0].1.is_cancelled());
    }

    #[test]
    fn a_panicking_query_poisons_the_engine() {
        let (host, _) = start();
        let outcome = host.dispatch_blocking(call(3, vec![]), context());
        assert_eq!(outcome.result.unwrap_err().code, "engine_failed");
        let outcome = host.dispatch_blocking(call(0, vec![Value::Int(1)]), context());
        assert_eq!(outcome.result.unwrap_err().code, "engine_failed");
    }
}

mod composite {
    use super::*;
    use crate::{Composite, ModuleEngine};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    fn tally(optional: bool, enabled: bool) -> ModuleEngine {
        ModuleEngine {
            descriptor: tally_descriptor(),
            start: Box::new(|| Box::new(Tally(0))),
            optional,
            enabled,
            depends: Vec::new(),
        }
    }

    fn tally_descriptor() -> &'static ProtocolDescriptor {
        static DESCRIPTOR: OnceLock<ProtocolDescriptor> = OnceLock::new();
        DESCRIPTOR.get_or_init(|| ProtocolDescriptor {
            modules: Vec::new(),
            events: Vec::new(),
            descriptor_version: DESCRIPTOR_VERSION,
            namespace: "tally".into(),
            version: 1,
            types: TypeTable::default(),
            state: vec![StateField {
                name: "count".into(),
                ty: Type::Int,
                doc: String::new(),
                content: false,
                stream: false,
                keyed: None,
                per_session: false,
            }],
            commands: vec![CommandSpec {
                id: "tally.bump".into(),
                name: "bump".into(),
                doc: String::new(),
                kind: OperationKind::Command,
                scope: Scope::Engine,
                params: vec![],
                result: Type::Int,
                errors: vec![],
                policy: CommandPolicy::default(),
                external: ExternalNames::derive("tally", "bump"),
                reads: vec![],
                on: None,
            }],
        })
    }

    /// A module engine counting its own bumps.
    struct Tally(i64);

    impl EngineProtocol for Tally {
        fn descriptor(&self) -> &'static ProtocolDescriptor {
            tally_descriptor()
        }
        fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
            assert_eq!(invocation.command, 0, "commands arrive with module indices");
            self.0 += 1;
            Ok(Value::Int(self.0))
        }
        fn snapshot(&self) -> Vec<Value> {
            vec![Value::Int(self.0)]
        }
    }

    /// A module engine counting how often it was woken.
    struct Woken(i64);

    impl EngineProtocol for Woken {
        fn descriptor(&self) -> &'static ProtocolDescriptor {
            tally_descriptor()
        }
        fn invoke(&mut self, _: &Invocation) -> Result<Value, CommandError> {
            Ok(Value::Int(self.0))
        }
        fn snapshot(&self) -> Vec<Value> {
            vec![Value::Int(self.0)]
        }
        fn wake(&mut self) {
            assert!(
                crate::wake::waker().is_some(),
                "wake runs with the waker current"
            );
            self.0 += 1;
        }
    }

    /// A module engine counting how often its state was taken.
    struct Watched(Arc<AtomicUsize>);

    impl EngineProtocol for Watched {
        fn descriptor(&self) -> &'static ProtocolDescriptor {
            tally_descriptor()
        }
        fn invoke(&mut self, _: &Invocation) -> Result<Value, CommandError> {
            Ok(Value::Unit)
        }
        fn snapshot(&self) -> Vec<Value> {
            self.0.fetch_add(1, Ordering::SeqCst);
            vec![Value::Int(0)]
        }
    }

    /// A module engine counting how often its state was taken, and saying
    /// whether its wakes change it.
    struct Waking {
        taken: Arc<AtomicUsize>,
        quiet: bool,
    }

    impl EngineProtocol for Waking {
        fn descriptor(&self) -> &'static ProtocolDescriptor {
            tally_descriptor()
        }
        fn invoke(&mut self, _: &Invocation) -> Result<Value, CommandError> {
            Ok(Value::Unit)
        }
        fn snapshot(&self) -> Vec<Value> {
            self.taken.fetch_add(1, Ordering::SeqCst);
            vec![Value::Int(0)]
        }
        fn quiet(&self) -> bool {
            self.quiet
        }
    }

    /// What a wake reads: the fields, and how often the module was read.
    fn woken(quiet: bool) -> (Vec<(usize, Value)>, usize) {
        let taken = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&taken);
        let module = ModuleEngine {
            descriptor: tally_descriptor(),
            start: Box::new(move || {
                Box::new(Waking {
                    taken: Arc::clone(&counted),
                    quiet,
                })
            }),
            optional: false,
            enabled: true,
            depends: Vec::new(),
        };
        let mut engine = Composite::new(Box::new(Counter(0)), vec![module]).unwrap();
        engine.wake();
        let fields = engine.woken_fields().unwrap();
        (fields, taken.load(Ordering::SeqCst))
    }

    #[test]
    fn a_quiet_module_is_not_read_after_a_wake() {
        assert_eq!(woken(true), (vec![(0, Value::Int(0))], 0));
    }

    #[test]
    fn a_module_that_is_not_quiet_is_read_after_a_wake() {
        let module = (1, Value::Int(0));
        assert_eq!(woken(false), (vec![(0, Value::Int(0)), module], 1));
    }

    #[test]
    fn a_module_state_is_taken_only_when_read() {
        let taken = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&taken);
        let module = ModuleEngine {
            descriptor: tally_descriptor(),
            start: Box::new(move || Box::new(Watched(Arc::clone(&counted)))),
            optional: false,
            enabled: true,
            depends: Vec::new(),
        };
        let host = Host::start(Composite::new(Box::new(Counter(0)), vec![module]).unwrap());
        let add = host.resolve("counter.add").unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let _subscription = host.subscribe(move |_| {
            let _ = sender.send(());
        });
        // The start's publishing is done.
        std::thread::sleep(Duration::from_millis(100));
        while receiver.try_recv().is_ok() {}
        let before = taken.load(Ordering::SeqCst);
        let outcome = host.dispatch_blocking(
            Invocation {
                command: add,
                params: vec![Value::Int(1)],
            },
            context(),
        );
        assert_eq!(outcome.result, Ok(Value::Unit));
        receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        // Neither the command nor post-command publishing snapshots an
        // untouched module.
        assert_eq!(taken.load(Ordering::SeqCst) - before, 0);
    }

    #[test]
    fn a_module_switched_on_is_woken_as_at_start() {
        let module = ModuleEngine {
            descriptor: tally_descriptor(),
            start: Box::new(|| Box::new(Woken(0))),
            optional: true,
            enabled: false,
            depends: Vec::new(),
        };
        let host = Host::start(Composite::new(Box::new(Counter(0)), vec![module]).unwrap());
        let switch = host.resolve("modules.set_enabled").unwrap();
        let outcome = host.dispatch_blocking(
            Invocation {
                command: switch,
                params: vec![Value::Text("tally".into()), Value::Bool(true)],
            },
            context(),
        );
        assert_eq!(
            outcome.result,
            Ok(Value::List(vec![Value::Text("tally".into())]))
        );
        // Off as the host started, it was woken once as it was switched on.
        assert_eq!(host.snapshot().1[1], Value::Int(1));
    }

    #[test]
    fn modules_answer_their_own_commands_inside_one_engine() {
        let engine = Composite::new(Box::new(Counter(5)), vec![tally(false, true)]).unwrap();
        let host = Host::start(engine);
        let descriptor = host.descriptor();
        assert_eq!(descriptor.modules, ["tally"]);
        let names: Vec<_> = descriptor.state.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["value", "tally.count"]);

        let bump = host.resolve("tally.bump").unwrap();
        assert_eq!(bump, 3, "module commands follow the shell's three");
        let (sender, receiver) = std::sync::mpsc::channel();
        let _subscription = host.subscribe(move |update| {
            sender.send(update.clone()).unwrap();
        });
        let outcome = host.dispatch_blocking(
            Invocation {
                command: bump,
                params: vec![],
            },
            context(),
        );
        assert_eq!(outcome.result, Ok(Value::Int(1)));
        let update = receiver.recv().unwrap();
        assert_eq!(update.changes, vec![(1, Value::Int(1))]);

        let add = host.resolve("counter.add").unwrap();
        let outcome = host.dispatch_blocking(
            Invocation {
                command: add,
                params: vec![Value::Int(2)],
            },
            context(),
        );
        assert_eq!(outcome.result, Ok(Value::Unit));
        assert_eq!(host.snapshot().1, vec![Value::Int(7), Value::Int(1)]);
    }

    #[test]
    fn a_module_cannot_reuse_the_shell_namespace() {
        struct Shadow;
        impl EngineProtocol for Shadow {
            fn descriptor(&self) -> &'static ProtocolDescriptor {
                descriptor()
            }
            fn invoke(&mut self, _: &Invocation) -> Result<Value, CommandError> {
                Ok(Value::Unit)
            }
            fn snapshot(&self) -> Vec<Value> {
                vec![Value::Int(0)]
            }
        }
        let shadow = ModuleEngine {
            descriptor: descriptor(),
            start: Box::new(|| Box::new(Shadow)),
            optional: false,
            enabled: true,
            depends: Vec::new(),
        };
        assert!(Composite::new(Box::new(Counter(0)), vec![shadow]).is_err());
    }

    /// A shell remembering which optional modules run.
    struct Remembering {
        saved: Option<Vec<String>>,
        changes: std::sync::Arc<Mutex<Vec<Vec<String>>>>,
    }

    impl EngineProtocol for Remembering {
        fn descriptor(&self) -> &'static ProtocolDescriptor {
            descriptor()
        }
        fn invoke(&mut self, _: &Invocation) -> Result<Value, CommandError> {
            Ok(Value::Unit)
        }
        fn snapshot(&self) -> Vec<Value> {
            vec![Value::Int(0)]
        }
        fn initial_modules(&self) -> Option<Vec<String>> {
            self.saved.clone()
        }
        fn modules_changed(&mut self, enabled: &[String]) {
            self.changes.lock().unwrap().push(enabled.to_vec());
        }
    }

    #[test]
    fn shell_can_queue_optional_module_changes() {
        struct Switching;
        impl EngineProtocol for Switching {
            fn descriptor(&self) -> &'static ProtocolDescriptor {
                descriptor()
            }
            fn snapshot(&self) -> Vec<Value> {
                vec![Value::Int(0)]
            }
            fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
                let enabled = matches!(invocation.params.first(), Some(Value::Int(n)) if *n > 0);
                outbox::call(
                    "modules",
                    0,
                    vec![Value::Text("tally".into()), Value::Bool(enabled)],
                );
                Ok(Value::Unit)
            }
        }
        let engine = Composite::new(Box::new(Switching), vec![tally(true, true)]).unwrap();
        let host = Host::start(engine);
        let change = host.resolve("counter.add").unwrap();
        let bump = host.resolve("tally.bump").unwrap();
        for enabled in [false, true] {
            host.dispatch_blocking(
                Invocation {
                    command: change,
                    params: vec![Value::Int(i64::from(enabled))],
                },
                context(),
            )
            .result
            .unwrap();
            let result = host
                .dispatch_blocking(
                    Invocation {
                        command: bump,
                        params: vec![],
                    },
                    context(),
                )
                .result;
            if enabled {
                assert_eq!(result, Ok(Value::Int(1)));
            } else {
                assert_eq!(result.unwrap_err().code, "module_disabled");
            }
        }
    }

    #[test]
    fn module_change_callbacks_reach_running_modules_before_the_command_returns() {
        fn availability_descriptor() -> &'static ProtocolDescriptor {
            static DESCRIPTOR: OnceLock<ProtocolDescriptor> = OnceLock::new();
            DESCRIPTOR.get_or_init(|| ProtocolDescriptor {
                namespace: "availability".into(),
                state: Vec::new(),
                commands: Vec::new(),
                ..tally_descriptor().clone()
            })
        }
        struct Availability;
        impl EngineProtocol for Availability {
            fn descriptor(&self) -> &'static ProtocolDescriptor {
                availability_descriptor()
            }
            fn snapshot(&self) -> Vec<Value> {
                Vec::new()
            }
            fn invoke(&mut self, _: &Invocation) -> Result<Value, CommandError> {
                unreachable!("availability has no commands")
            }
        }
        struct Notifying;
        impl EngineProtocol for Notifying {
            fn descriptor(&self) -> &'static ProtocolDescriptor {
                descriptor()
            }
            fn snapshot(&self) -> Vec<Value> {
                vec![Value::Int(0)]
            }
            fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
                let enabled = matches!(invocation.params.first(), Some(Value::Int(n)) if *n > 0);
                outbox::call(
                    "modules",
                    0,
                    vec![Value::Text("availability".into()), Value::Bool(enabled)],
                );
                Ok(Value::Unit)
            }
            fn modules_changed(&mut self, enabled: &[String]) {
                assert_eq!(
                    outbox::state_of("availability").is_some(),
                    enabled.iter().any(|id| id == "availability"),
                    "callbacks read module state after the switch"
                );
                outbox::call("tally", 0, Vec::new());
            }
        }
        let availability = ModuleEngine {
            descriptor: availability_descriptor(),
            start: Box::new(|| Box::new(Availability)),
            optional: true,
            enabled: true,
            depends: Vec::new(),
        };
        let mut engine =
            Composite::new(Box::new(Notifying), vec![availability, tally(false, true)]).unwrap();
        let switch = engine
            .descriptor()
            .commands
            .iter()
            .position(|command| command.id == "modules.set_enabled")
            .unwrap();
        let mut notifications = 0;
        // Use Composite directly so a Host's initial wake cannot flush a
        // callback left pending by the command under test.
        for via_shell in [false, true] {
            for enabled in [false, true] {
                let invocation = if via_shell {
                    Invocation {
                        command: 0,
                        params: vec![Value::Int(i64::from(enabled))],
                    }
                } else {
                    Invocation {
                        command: switch,
                        params: vec![Value::Text("availability".into()), Value::Bool(enabled)],
                    }
                };
                engine.invoke(&invocation).unwrap();
                notifications += 1;
                assert_eq!(engine.snapshot()[1], Value::Int(notifications));
                assert!(
                    outbox::take().is_empty(),
                    "the callback leaves no delayed calls"
                );
            }
        }
        engine
            .invoke(&Invocation {
                command: switch,
                params: vec![Value::Text("availability".into()), Value::Bool(true)],
            })
            .unwrap();
        assert_eq!(engine.snapshot()[1], Value::Int(notifications));
    }

    #[test]
    fn optional_modules_switch_off_and_on() {
        let changes = std::sync::Arc::new(Mutex::new(Vec::new()));
        let shell = Remembering {
            saved: None,
            changes: changes.clone(),
        };
        let engine = Composite::new(Box::new(shell), vec![tally(true, true)]).unwrap();
        let host = Host::start(engine);
        let bump = host.resolve("tally.bump").unwrap();
        let switch = host.resolve("modules.set_enabled").unwrap();
        let call = |command: usize, params: Vec<Value>| {
            host.dispatch_blocking(Invocation { command, params }, context())
                .result
        };
        assert_eq!(call(bump, vec![]), Ok(Value::Int(1)));
        // Off: the commands answer `module_disabled`, the state is idle.
        assert_eq!(
            call(
                switch,
                vec![Value::Text("tally".into()), Value::Bool(false)]
            ),
            Ok(Value::List(vec![Value::Text("tally".into())]))
        );
        assert_eq!(call(bump, vec![]).unwrap_err().code, "module_disabled");
        assert_eq!(
            host.snapshot().1,
            vec![Value::Int(0), Value::Int(0), Value::Bool(false)]
        );
        // On again: a new engine, starting over.
        call(switch, vec![Value::Text("tally".into()), Value::Bool(true)]).unwrap();
        assert_eq!(call(bump, vec![]), Ok(Value::Int(1)));
        // Switching to the current setting changes nothing.
        assert_eq!(
            call(switch, vec![Value::Text("tally".into()), Value::Bool(true)]),
            Ok(Value::List(vec![]))
        );
        assert_eq!(
            call(switch, vec![Value::Text("other".into()), Value::Bool(true)])
                .unwrap_err()
                .code,
            "unknown_module"
        );
        assert_eq!(
            *changes.lock().unwrap(),
            vec![Vec::<String>::new(), vec!["tally".to_string()]]
        );
    }

    #[test]
    fn saved_choices_win_over_defaults() {
        let shell = Remembering {
            saved: Some(vec![]),
            changes: Default::default(),
        };
        let engine = Composite::new(Box::new(shell), vec![tally(true, true)]).unwrap();
        assert_eq!(engine.snapshot()[2], Value::Bool(false));
    }

    #[test]
    fn composite_invoked_fields_and_woken_fields_short_circuit_when_empty() {
        struct DirtyPart {
            desc: &'static ProtocolDescriptor,
            value: i64,
            dirty: Option<Vec<(usize, Value)>>,
            snapshots: Arc<AtomicUsize>,
        }

        impl EngineProtocol for DirtyPart {
            fn descriptor(&self) -> &'static ProtocolDescriptor {
                self.desc
            }
            fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
                if invocation.command == 0
                    && let Some(Value::Int(amount)) = invocation.params.first()
                {
                    if *amount != 0 {
                        self.value += *amount;
                        self.dirty = Some(vec![(0, Value::Int(self.value))]);
                    } else {
                        self.dirty = Some(Vec::new());
                    }
                } else {
                    self.dirty = Some(Vec::new());
                }
                Ok(Value::Unit)
            }
            fn snapshot(&self) -> Vec<Value> {
                self.snapshots.fetch_add(1, Ordering::SeqCst);
                vec![Value::Int(self.value)]
            }
            fn invoked_fields(&mut self) -> Option<Vec<(usize, Value)>> {
                self.dirty.take()
            }
            fn woken_fields(&mut self) -> Option<Vec<(usize, Value)>> {
                Some(Vec::new())
            }
        }

        let shell_snaps = Arc::new(AtomicUsize::new(0));
        let mod_snaps = Arc::new(AtomicUsize::new(0));
        let shell = DirtyPart {
            desc: descriptor(),
            value: 0,
            dirty: None,
            snapshots: Arc::clone(&shell_snaps),
        };
        let mod_snaps_clone = Arc::clone(&mod_snaps);
        let module = ModuleEngine {
            descriptor: tally_descriptor(),
            start: Box::new(move || {
                Box::new(DirtyPart {
                    desc: tally_descriptor(),
                    value: 0,
                    dirty: None,
                    snapshots: Arc::clone(&mod_snaps_clone),
                })
            }),
            optional: false,
            enabled: true,
            depends: Vec::new(),
        };

        let mut composite = Composite::new(Box::new(shell), vec![module]).unwrap();
        composite.wake();
        assert_eq!(composite.woken_fields(), Some(Vec::new()));
        assert_eq!(shell_snaps.load(Ordering::SeqCst), 0);
        assert_eq!(mod_snaps.load(Ordering::SeqCst), 0);

        let host = Host::start_local(composite);
        assert_eq!(shell_snaps.load(Ordering::SeqCst), 1);
        assert_eq!(mod_snaps.load(Ordering::SeqCst), 1);

        let updates = Arc::new(AtomicUsize::new(0));
        let updates_clone = Arc::clone(&updates);
        let _sub = host.subscribe(move |_| {
            updates_clone.fetch_add(1, Ordering::SeqCst);
        });

        let add = host.resolve("counter.add").unwrap();
        let bump = host.resolve("tally.bump").unwrap();

        // Both no-op shell and no-op module return empty dirty lists -> zero snapshots, zero updates.
        let noop_shell = host.dispatch_blocking(
            Invocation {
                command: add,
                params: vec![Value::Int(0)],
            },
            context(),
        );
        assert_eq!(noop_shell.revision, 0);
        let noop_mod = host.dispatch_blocking(
            Invocation {
                command: bump,
                params: vec![],
            },
            context(),
        );
        assert_eq!(noop_mod.revision, 0);
        assert_eq!(shell_snaps.load(Ordering::SeqCst), 1);
        assert_eq!(mod_snaps.load(Ordering::SeqCst), 1);
        assert_eq!(updates.load(Ordering::SeqCst), 0);

        // Changing shell's field only publishes that field without calling full snapshot.
        let changed = host.dispatch_blocking(
            Invocation {
                command: add,
                params: vec![Value::Int(5)],
            },
            context(),
        );
        assert_eq!(changed.revision, 1);
        assert_eq!(shell_snaps.load(Ordering::SeqCst), 1);
        assert_eq!(mod_snaps.load(Ordering::SeqCst), 1);
        assert_eq!(updates.load(Ordering::SeqCst), 1);
        assert_eq!(host.snapshot().1, vec![Value::Int(5), Value::Int(0)]);
    }
}

/// An engine that hands its work to another thread and takes the result in
/// when that thread wakes it.
mod background {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    struct Slow {
        value: i64,
        done: Arc<Mutex<Vec<i64>>>,
        wakes: Arc<AtomicUsize>,
    }

    impl EngineProtocol for Slow {
        fn descriptor(&self) -> &'static ProtocolDescriptor {
            descriptor()
        }
        fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
            let Value::Int(amount) = invocation.params[0] else {
                unreachable!()
            };
            let waker = wake::waker().expect("a command knows its engine's waker");
            let done = Arc::clone(&self.done);
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(20));
                done.lock().unwrap().push(amount);
                assert!(waker.wake());
            });
            Ok(Value::Unit)
        }
        fn snapshot(&self) -> Vec<Value> {
            vec![Value::Int(self.value)]
        }
        fn wake(&mut self) {
            self.wakes.fetch_add(1, Ordering::SeqCst);
            assert!(wake::waker().is_some(), "wake runs with the waker current");
            self.value += self.done.lock().unwrap().drain(..).sum::<i64>();
        }
    }

    #[test]
    fn work_done_elsewhere_reaches_the_state_through_a_wake() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let host = Host::start(Slow {
            value: 0,
            done: Arc::default(),
            wakes: Arc::clone(&wakes),
        });
        let (sender, receiver) = channel();
        let _subscription = host.subscribe(move |update| {
            let _ = sender.send(update.changes.clone());
        });
        let outcome = host.dispatch_blocking(
            Invocation {
                command: 0,
                params: vec![Value::Int(5)],
            },
            context(),
        );
        assert_eq!(outcome.result, Ok(Value::Unit));
        // The command returned before the work was done.
        assert_eq!(host.snapshot().1, vec![Value::Int(0)]);
        let changes = receiver.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(changes, vec![(0, Value::Int(5))]);
        // Once as the host started, once for the work.
        assert_eq!(wakes.load(Ordering::SeqCst), 2);
        assert!(wake::waker().is_none(), "no waker outside the engine");
    }

    #[test]
    fn a_waker_outliving_its_engine_reports_that_nothing_runs() {
        let host = Host::start(Slow {
            value: 0,
            done: Arc::default(),
            wakes: Arc::default(),
        });
        let (sender, receiver) = channel();
        host.dispatch(
            Invocation {
                command: 0,
                params: vec![Value::Int(1)],
            },
            context(),
            move |_| {
                let _ = sender.send(wake::waker());
            },
        );
        let waker = receiver
            .recv_timeout(Duration::from_secs(5))
            .unwrap()
            .expect("replies run on the engine thread");
        host.stop();
        drop(host);
        thread::sleep(Duration::from_millis(100));
        assert!(!waker.wake());
    }
}

mod per_session {
    use super::*;
    use std::collections::BTreeMap;
    use std::sync::{Arc, Mutex};

    fn scoped_descriptor() -> &'static ProtocolDescriptor {
        static DESC: OnceLock<ProtocolDescriptor> = OnceLock::new();
        DESC.get_or_init(|| ProtocolDescriptor {
            descriptor_version: DESCRIPTOR_VERSION,
            namespace: "media_demo".into(),
            version: 1,
            types: TypeTable::default(),
            state: vec![
                StateField {
                    name: "library_count".into(),
                    ty: Type::Int,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                    per_session: false,
                },
                StateField {
                    name: "playing".into(),
                    ty: Type::Bool,
                    doc: String::new(),
                    content: false,
                    stream: false,
                    keyed: None,
                    per_session: true,
                },
                StateField {
                    name: "title".into(),
                    ty: Type::Text,
                    doc: String::new(),
                    content: true,
                    stream: false,
                    keyed: None,
                    per_session: true,
                },
            ],
            commands: vec![
                CommandSpec {
                    id: "media_demo.play".into(),
                    name: "play".into(),
                    doc: String::new(),
                    kind: OperationKind::Command,
                    scope: Scope::Engine,
                    params: vec![ParamSpec {
                        name: "title".into(),
                        ty: Type::Text,
                        doc: String::new(),
                    }],
                    result: Type::Unit,
                    errors: vec![],
                    policy: CommandPolicy::default(),
                    external: ExternalNames::derive("media_demo", "play"),
                    reads: vec![],
                    on: None,
                },
                CommandSpec {
                    id: "media_demo.add_item".into(),
                    name: "add_item".into(),
                    doc: String::new(),
                    kind: OperationKind::Command,
                    scope: Scope::Engine,
                    params: vec![],
                    result: Type::Unit,
                    errors: vec![],
                    policy: CommandPolicy::default(),
                    external: ExternalNames::derive("media_demo", "add_item"),
                    reads: vec![],
                    on: None,
                },
            ],
            events: vec![],
            modules: vec![],
        })
    }

    struct ScopedEngine {
        library_count: i64,
        primary_playing: bool,
        primary_title: String,
        sessions: BTreeMap<String, (bool, String)>,
        closed: Arc<Mutex<Vec<String>>>,
    }

    impl EngineProtocol for ScopedEngine {
        fn descriptor(&self) -> &'static ProtocolDescriptor {
            scoped_descriptor()
        }

        fn invoke(&mut self, invocation: &Invocation) -> Result<Value, CommandError> {
            match invocation.command {
                0 => {
                    let title = match invocation.params.first() {
                        Some(Value::Text(t)) => t.clone(),
                        _ => String::new(),
                    };
                    if current_is_primary_session() {
                        self.primary_playing = true;
                        self.primary_title = title;
                    } else if let Some(sid) = current_session() {
                        self.sessions.insert(sid, (true, title));
                    }
                    Ok(Value::Unit)
                }
                1 => {
                    self.library_count += 1;
                    Ok(Value::Unit)
                }
                _ => Err(CommandError::new("unknown_command", "unknown")),
            }
        }

        fn snapshot(&self) -> Vec<Value> {
            vec![
                Value::Int(self.library_count),
                Value::Bool(self.primary_playing),
                Value::Text(self.primary_title.clone()),
            ]
        }

        fn snapshot_for(&self, session_id: Option<&str>) -> Vec<Value> {
            let (playing, title) = session_id
                .and_then(|sid| self.sessions.get(sid))
                .cloned()
                .unwrap_or_else(|| (self.primary_playing, self.primary_title.clone()));
            vec![
                Value::Int(self.library_count),
                Value::Bool(playing),
                Value::Text(title),
            ]
        }

        fn snapshot_session_fields(
            &self,
            session_id: &str,
            indices: Option<&[usize]>,
        ) -> Vec<(usize, Value)> {
            let (playing, title) = self
                .sessions
                .get(session_id)
                .cloned()
                .unwrap_or_else(|| (false, String::new()));
            let mut out = Vec::new();
            if indices.is_none_or(|f| f.contains(&1)) {
                out.push((1, Value::Bool(playing)));
            }
            if indices.is_none_or(|f| f.contains(&2)) {
                out.push((2, Value::Text(title)));
            }
            out
        }

        fn session_opened(&mut self, session_id: &str) {
            if !current_is_primary_session() {
                self.sessions
                    .entry(session_id.to_string())
                    .or_insert_with(|| (false, String::new()));
            }
        }

        fn session_closed(&mut self, session_id: &str) {
            self.sessions.remove(session_id);
            self.closed.lock().unwrap().push(session_id.to_string());
        }
    }

    #[test]
    fn per_session_state_is_isolated_between_primary_and_remote_sessions() {
        let closed = Arc::new(Mutex::new(Vec::new()));
        let host = Host::start_local(ScopedEngine {
            library_count: 10,
            primary_playing: false,
            primary_title: String::new(),
            sessions: BTreeMap::new(),
            closed: Arc::clone(&closed),
        });
        host.set_primary_session("engine-ui".into());
        host.open_session("engine-ui".into());
        host.open_session("engine-web1".into());
        host.open_session("engine-web2".into());

        let primary_updates = Arc::new(Mutex::new(Vec::new()));
        let web1_updates = Arc::new(Mutex::new(Vec::new()));
        let web2_updates = Arc::new(Mutex::new(Vec::new()));

        let p_log = Arc::clone(&primary_updates);
        let _sub_p = host.subscribe_session(Some("engine-ui".into()), move |u| {
            p_log.lock().unwrap().push(u.clone());
        });
        let w1_log = Arc::clone(&web1_updates);
        let _sub_w1 = host.subscribe_session(Some("engine-web1".into()), move |u| {
            w1_log.lock().unwrap().push(u.clone());
        });
        let w2_log = Arc::clone(&web2_updates);
        let _sub_w2 = host.subscribe_session(Some("engine-web2".into()), move |u| {
            w2_log.lock().unwrap().push(u.clone());
        });

        // 1. WebUI #1 starts playback -> only web1 sees playing=true.
        host.dispatch_blocking(
            Invocation {
                command: 0,
                params: vec![Value::Text("Episode 1".into())],
            },
            CallContext::new(Entry::Web, "w1-play").with_session("engine-web1"),
        );
        assert!(primary_updates.lock().unwrap().is_empty());
        assert!(web2_updates.lock().unwrap().is_empty());
        assert_eq!(web1_updates.lock().unwrap().len(), 1);
        assert_eq!(
            host.snapshot_for(Some("engine-web1")).1,
            vec![
                Value::Int(10),
                Value::Bool(true),
                Value::Text("Episode 1".into()),
            ]
        );
        assert_eq!(
            host.snapshot_for(Some("engine-ui")).1,
            vec![
                Value::Int(10),
                Value::Bool(false),
                Value::Text(String::new())
            ]
        );
        assert_eq!(
            host.snapshot_for(Some("engine-web2")).1,
            vec![
                Value::Int(10),
                Value::Bool(false),
                Value::Text(String::new())
            ]
        );

        // 2. WebUI #1 mutates shared state -> all three receive library_count=11 only.
        host.dispatch_blocking(
            Invocation {
                command: 1,
                params: vec![],
            },
            CallContext::new(Entry::Web, "w1-add").with_session("engine-web1"),
        );
        assert_eq!(primary_updates.lock().unwrap().len(), 1);
        assert_eq!(
            primary_updates.lock().unwrap()[0].changes,
            vec![(0, Value::Int(11))]
        );
        assert_eq!(web2_updates.lock().unwrap().len(), 1);
        assert_eq!(
            web2_updates.lock().unwrap()[0].changes,
            vec![(0, Value::Int(11))]
        );
        assert_eq!(web1_updates.lock().unwrap().len(), 2);
        assert_eq!(
            web1_updates.lock().unwrap()[1].changes,
            vec![(0, Value::Int(11))]
        );

        // 3. CLI call without explicit session_id targets primary session only.
        host.dispatch_blocking(
            Invocation {
                command: 0,
                params: vec![Value::Text("Local Movie".into())],
            },
            CallContext::new(Entry::Cli, "cli-play"),
        );
        assert_eq!(primary_updates.lock().unwrap().len(), 2);
        assert_eq!(web1_updates.lock().unwrap().len(), 2);
        assert_eq!(web2_updates.lock().unwrap().len(), 1);
        assert_eq!(
            host.snapshot().1,
            vec![
                Value::Int(11),
                Value::Bool(true),
                Value::Text("Local Movie".into()),
            ]
        );
        assert_eq!(
            host.snapshot_for(Some("engine-web1")).1,
            vec![
                Value::Int(11),
                Value::Bool(true),
                Value::Text("Episode 1".into()),
            ]
        );
        assert_eq!(
            host.snapshot_for(Some("engine-web2")).1,
            vec![
                Value::Int(11),
                Value::Bool(false),
                Value::Text(String::new()),
            ]
        );

        // 4. Closing web1 notifies the engine and clears its cached overrides.
        host.close_session("engine-web1");
        assert_eq!(*closed.lock().unwrap(), vec!["engine-web1".to_string()]);
    }
}
