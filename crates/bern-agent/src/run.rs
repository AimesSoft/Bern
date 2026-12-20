use super::*;
pub use bern_adapter_cli::in_process::AgentCatalog;
use bern_adapter_cli::in_process::InProcessCli;
use bern_protocol::Cancellation;
use futures_channel::oneshot;
use futures_util::{
    FutureExt,
    future::{BoxFuture, Either, Shared, select},
};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Clone)]
pub struct Cancel {
    token: Cancellation,
    signal: Shared<BoxFuture<'static, ()>>,
    sender: Arc<Mutex<Option<oneshot::Sender<()>>>>,
}
impl Default for Cancel {
    fn default() -> Self {
        Self::new()
    }
}
impl Cancel {
    pub fn new() -> Self {
        let (tx, rx) = oneshot::channel();
        Self {
            token: Cancellation::new(),
            signal: rx.map(|_| ()).boxed().shared(),
            sender: Arc::new(Mutex::new(Some(tx))),
        }
    }
    pub fn cancel(&self) {
        self.token.cancel();
        if let Some(tx) = self.sender.lock().unwrap().take() {
            let _ = tx.send(());
        }
    }
    pub fn check(&self) -> Result<()> {
        if self.token.is_cancelled() {
            Err(Error::new("cancelled", "Run cancelled"))
        } else {
            Ok(())
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn signal(&self) -> Shared<BoxFuture<'static, ()>> {
        self.signal.clone()
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn cancellation(&self) -> Cancellation {
        self.token.clone()
    }
}
pub(crate) async fn bounded<T>(
    work: impl Future<Output = Result<T>>,
    cancel: &Cancel,
    ms: u32,
) -> Result<T> {
    cancel.check()?;
    match select(
        Box::pin(work),
        Box::pin(select(cancel.signal.clone(), Box::pin(delay(ms)))),
    )
    .await
    {
        Either::Left((result, _)) => {
            cancel.check()?;
            result
        }
        Either::Right((Either::Left(_), _)) => Err(Error::new("cancelled", "Run cancelled")),
        Either::Right((Either::Right(_), _)) => Err(Error::new("step_timeout", "Step timed out")),
    }
}
/// Enforce an idle timeout that resets whenever `activity` advances, capped by
/// `max_ms` so active streaming completions are not cut off mid-response.
pub(crate) async fn bounded_idle<T>(
    work: impl Future<Output = Result<T>>,
    cancel: &Cancel,
    idle_ms: u32,
    max_ms: u32,
    activity: Arc<AtomicU64>,
) -> Result<T> {
    cancel.check()?;
    let max_ms = max_ms.max(idle_ms);
    let mut work = Box::pin(work);
    let mut elapsed: u32 = 0;
    loop {
        let seen = activity.load(Ordering::Acquire);
        let slice = idle_ms.min(max_ms.saturating_sub(elapsed));
        if slice == 0 {
            return Err(Error::new("step_timeout", "Step timed out"));
        }
        match select(
            work.as_mut(),
            Box::pin(select(cancel.signal.clone(), Box::pin(delay(slice)))),
        )
        .await
        {
            Either::Left((result, _)) => {
                cancel.check()?;
                return result;
            }
            Either::Right((Either::Left(_), _)) => {
                return Err(Error::new("cancelled", "Run cancelled"));
            }
            Either::Right((Either::Right(_), _)) => {
                elapsed = elapsed.saturating_add(slice);
                if activity.load(Ordering::Acquire) == seen || elapsed >= max_ms {
                    return Err(Error::new("step_timeout", "Step timed out"));
                }
            }
        }
    }
}
pub trait CommandDispatcher: Send + Sync {
    /// Custom dispatchers without a typed catalog keep their authorized help text.
    fn catalog(&self) -> Result<Option<AgentCatalog>> {
        Ok(None)
    }
    fn resolve(&self, input: CliInput) -> Result<CliCall>;
    fn execute(
        &self,
        call: CliCall,
        policy: Arc<CliPolicy>,
        cancel: Cancellation,
    ) -> Task<'_, Result<Value>>;
}
impl CommandDispatcher for InProcessCli {
    fn catalog(&self) -> Result<Option<AgentCatalog>> {
        Ok(Some(self.agent_catalog()))
    }
    fn resolve(&self, input: CliInput) -> Result<CliCall> {
        Ok(InProcessCli::resolve(self, input)?)
    }
    fn execute(
        &self,
        call: CliCall,
        policy: Arc<CliPolicy>,
        cancel: Cancellation,
    ) -> Task<'_, Result<Value>> {
        Box::pin(async move {
            let (tx, rx) = oneshot::channel();
            let input = CliInput::Command {
                target: call.target,
                params: call.params,
                session: call.session,
            };
            self.dispatch_agent(
                input,
                policy,
                cancel,
                Box::new(move |r| {
                    let _ = tx.send(r);
                }),
            );
            Ok(rx
                .await
                .map_err(|_| Error::new("cli_unavailable", "Command host stopped"))??)
        })
    }
}
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    WebSearch {
        source: String,
        query: String,
    },
    RememberSkill {
        skill: Skill,
    },
    ForgetSkill {
        id: String,
    },
    Command {
        target: String,
        params: Value,
        session: Option<String>,
        read_only: bool,
    },
    Plugin {
        id: String,
        operation: String,
        details: Value,
    },
    RemotePeer {
        peer: String,
        operation: String,
        detail: String,
        read_only: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Ask,
    Deny,
}
pub trait Authorizer: Send + Sync {
    fn decide(&self, action: &Action) -> Decision;
}
impl<F: Fn(&Action) -> Decision + Send + Sync> Authorizer for F {
    fn decide(&self, a: &Action) -> Decision {
        self(a)
    }
}
fn default_policy(action: &Action, automatic: bool) -> Decision {
    match action {
        Action::RememberSkill { .. } | Action::ForgetSkill { .. } if automatic => Decision::Allow,
        Action::Command {
            read_only: true, ..
        } => Decision::Allow,
        Action::RemotePeer {
            read_only: true, ..
        } => Decision::Allow,
        _ => Decision::Ask,
    }
}
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    PlanChanged {
        plan: Plan,
    },
    SubtaskStarted {
        goal: String,
    },
    SubtaskFinished {
        goal: String,
        ok: bool,
    },
    ContextCompacted {
        messages: usize,
    },
    SkillRemembered {
        id: String,
    },
    SkillForgotten {
        id: String,
    },
    SkillLearningSkipped {
        error: Error,
    },
    Thinking {
        step: u16,
    },
    ReasoningStepDone,
    WebToolProgress {
        id: String,
        action: String,
        detail: String,
        status: String,
    },
    WebSource {
        title: String,
        url: String,
    },
    UrlCitation {
        title: String,
        url: String,
        start_index: u64,
        end_index: u64,
    },
    ReasoningDelta {
        text: String,
    },
    TextDelta {
        text: String,
    },
    ToolStarted {
        name: String,
    },
    ToolFinished {
        name: String,
        ok: bool,
    },
    PluginInstallRequested {
        id: String,
    },
    AwaitingApproval {
        id: u64,
        action: Action,
    },
    PluginsChanged,
    Completed {
        text: String,
    },
    Cancelled,
    Failed {
        error: Error,
    },
}
type Sink = Arc<dyn Fn(Event) + Send + Sync>;
struct RunState {
    cancel: Cancel,
    approvals: Mutex<BTreeMap<u64, oneshot::Sender<bool>>>,
    seq: AtomicU64,
    sink: Sink,
}
#[derive(Clone)]
pub struct RunHandle(Arc<RunState>);
impl RunHandle {
    pub fn cancel(&self) {
        self.0.cancel.cancel();
        self.0.approvals.lock().unwrap().clear()
    }
    pub fn respond(&self, id: u64, allow: bool) -> bool {
        self.0
            .approvals
            .lock()
            .unwrap()
            .remove(&id)
            .is_some_and(|tx| tx.send(allow).is_ok())
    }
    pub(crate) fn emit(&self, event: Event) {
        (self.0.sink)(event)
    }
    pub(crate) fn cancel_token(&self) -> &Cancel {
        &self.0.cancel
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum ProviderWeb {
    Off,
    Hosted,
    Direct,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SkillLearning {
    Off,
    Reviewed,
    Automatic,
}

#[derive(Clone)]
pub struct Agent {
    pub settings: Arc<Settings>,
    model: Arc<dyn ModelClient>,
    cli: Arc<dyn CommandDispatcher>,
    pub(crate) config: Config,
    policy: Arc<CliPolicy>,
    auth: Option<Arc<dyn Authorizer>>,
    search: Option<Arc<dyn SearchProvider>>,
    screen_capture: Option<Arc<dyn ScreenCapture>>,
    peers: Option<Arc<PeerRegistry>>,
    provider_web_tools: ProviderWeb,
    application: ApplicationSkills,
    skills: Option<Arc<Skills>>,
    learning: SkillLearning,
    skill_commands: fn(&CliCall) -> SkillStep<'_>,
    history_bytes: usize,
    #[cfg(feature = "javascript")]
    pub(crate) plugins: Option<Arc<Plugins>>,
}
impl Agent {
    pub fn new(
        config: Config,
        model: Arc<dyn ModelClient>,
        cli: Arc<dyn CommandDispatcher>,
        store: Arc<dyn SettingsStore>,
    ) -> Self {
        Self::from_settings(Arc::new(Settings::new(config, store)), model, cli)
    }
    fn from_settings(
        settings: Arc<Settings>,
        model: Arc<dyn ModelClient>,
        cli: Arc<dyn CommandDispatcher>,
    ) -> Self {
        let config = settings.config.clone();
        Self {
            application: settings.application,
            settings,
            model,
            cli,
            config,
            policy: Arc::new(CliPolicy::allow_all()),
            auth: None,
            search: None,
            screen_capture: None,
            peers: None,
            provider_web_tools: ProviderWeb::Off,
            skills: None,
            learning: SkillLearning::Off,
            skill_commands: |_| SkillStep::Default,
            history_bytes: 262_144,
            #[cfg(feature = "javascript")]
            plugins: None,
        }
    }
    pub fn with_permissions(mut self, policy: CliPolicy, auth: impl Authorizer + 'static) -> Self {
        self.policy = Arc::new(policy);
        self.auth = Some(Arc::new(auth));
        self
    }
    #[cfg(feature = "javascript")]
    pub fn with_plugins(mut self, plugins: Arc<Plugins>) -> Self {
        self.plugins = Some(plugins);
        self
    }
    /// Allow the model provider to perform its own web searches and URL reads
    /// during a conversation, using the active account. Only supported endpoints
    /// receive provider-specific tool declarations.
    pub fn with_provider_web_tools(mut self) -> Self {
        self.provider_web_tools = ProviderWeb::Hosted;
        self
    }
    /// Expose the official DeepSeek Search and Fetch APIs to the model as ordinary functions.
    /// Each request uses the configured official account and passes through WebSearch authorization.
    pub fn with_deepseek_web_api(mut self) -> Self {
        self.provider_web_tools = ProviderWeb::Direct;
        self
    }
    pub fn with_web_search(mut self, provider: Arc<dyn SearchProvider>) -> Self {
        self.search = Some(provider);
        self
    }
    /// Supply a custom screen-capture provider for the built-in `see_screen` tool.
    /// Without one, `see_screen` captures via the running application's built-in
    /// `window.screenshot` command when permitted by `CliPolicy`.
    pub fn with_screen_capture(mut self, provider: Arc<dyn ScreenCapture>) -> Self {
        self.screen_capture = Some(provider);
        self
    }
    /// Attach a registry of LAN peer assistants that this agent can inspect and collaborate with.
    pub fn with_peers(mut self, peers: Arc<PeerRegistry>) -> Self {
        self.peers = Some(peers);
        self
    }
    pub(crate) fn has_enabled_peers(&self) -> bool {
        self.peers
            .as_ref()
            .is_some_and(|peers| peers.has_peers_available())
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn cli_dispatcher(&self) -> &Arc<dyn CommandDispatcher> {
        &self.cli
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn cli_policy(&self) -> &Arc<CliPolicy> {
        &self.policy
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn authorizer(&self) -> Option<&Arc<dyn Authorizer>> {
        self.auth.as_ref()
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn with_scoped_cli(mut self, cli: Arc<dyn CommandDispatcher>) -> Self {
        self.cli = cli;
        self
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn with_authorizer(mut self, auth: impl Authorizer + 'static) -> Self {
        self.auth = Some(Arc::new(auth));
        self
    }
    /// Supply additional immutable metadata to a manually constructed agent.
    pub fn with_application_skills(mut self, application: ApplicationSkills) -> Self {
        self.application = application;
        self
    }
    pub(crate) fn automatic_learning(&self) -> bool {
        self.learning == SkillLearning::Automatic
    }
    /// Attach persistent learned skills for explicit tool access (`list_skills`,
    /// `read_skill`, `save_skill`, `delete_skill`) without background end-of-turn extraction.
    pub fn with_skills(mut self, skills: Arc<Skills>) -> Self {
        self.skills = Some(skills);
        self.learning = SkillLearning::Off;
        self
    }
    /// Review candidates from all successful tool turns. The default authorizer asks.
    pub fn with_skill_learning(mut self, skills: Arc<Skills>) -> Self {
        self.skills = Some(skills);
        self.learning = SkillLearning::Reviewed;
        self
    }
    /// Learn new, reusable procedures selectively. A custom authorizer still has
    /// the final say on every eligible RememberSkill action.
    pub fn with_automatic_skill_learning(mut self, skills: Arc<Skills>) -> Self {
        self.skills = Some(skills);
        self.learning = SkillLearning::Automatic;
        self
    }
    /// Describe host-specific validation and rollback commands for automatic learning.
    pub fn with_skill_commands(mut self, classify: fn(&CliCall) -> SkillStep<'_>) -> Self {
        self.skill_commands = classify;
        self
    }
    /// Byte budget for conversation history, excluding the current tool catalog and manual.
    pub fn with_history_budget(mut self, bytes: usize) -> Result<Self> {
        if !(8192..=1048576).contains(&bytes) {
            return Err(Error::new(
                "invalid_budget",
                "Choose 8 KiB to 1 MiB of history",
            ));
        }
        self.history_bytes = bytes;
        Ok(self)
    }
    pub fn start(
        &self,
        input: impl Into<String>,
        events: impl Fn(Event) + Send + Sync + 'static,
    ) -> RunHandle {
        self.start_in(Session::default(), input, events)
    }
    pub fn start_in(
        &self,
        session: Session,
        input: impl Into<String>,
        events: impl Fn(Event) + Send + Sync + 'static,
    ) -> RunHandle {
        self.start_in_with_context(session, input, "", events)
    }
    /// Prepend host context to the message without treating it as user intent.
    pub fn start_in_with_context(
        &self,
        session: Session,
        input: impl Into<String>,
        context: &str,
        events: impl Fn(Event) + Send + Sync + 'static,
    ) -> RunHandle {
        // Claim synchronously, so the first submit always owns the session.
        let lease = session.enter();
        let mut input = input.into();
        let intent = self
            .automatic_learning()
            .then(|| Intent::from_prompt(&input));
        if !context.is_empty() {
            input = format!("{context}\n\n{input}");
        }
        let this = self.clone();
        self.launch(events, move |handle| async move {
            this.chat(input, intent, &handle, &mut lease?.state).await
        })
    }
    fn launch<F, Fut>(&self, events: impl Fn(Event) + Send + Sync + 'static, f: F) -> RunHandle
    where
        F: FnOnce(RunHandle) -> Fut + Send + 'static,
        Fut: Future<Output = Result<String>> + 'static,
    {
        let handle = RunHandle(Arc::new(RunState {
            cancel: Cancel::new(),
            approvals: Mutex::new(BTreeMap::new()),
            seq: AtomicU64::new(1),
            sink: Arc::new(events),
        }));
        let run = handle.clone();
        spawn(move || async move {
            let result = f(run.clone()).await;
            run.0.approvals.lock().unwrap().clear();
            let terminal = match result {
                _ if run.0.cancel.check().is_err() => Event::Cancelled,
                Ok(text) => Event::Completed { text },
                Err(error) => Event::Failed { error },
            };
            run.emit(terminal);
        });
        handle
    }
    async fn chat(
        &self,
        input: String,
        intent: Option<Intent>,
        run: &RunHandle,
        state: &mut SessionSnapshot,
    ) -> Result<String> {
        let account = self.settings.account()?;
        let scope = account.session_scope();
        if let Some(endpoint) = &state.endpoint
            && endpoint != &scope
        {
            return Err(Error::new(
                "session_endpoint_changed",
                "Start a new conversation for this model endpoint",
            ));
        }
        state.endpoint = Some(scope);
        if account.provider.is_cli() {
            return cli::run_turn(
                &account,
                &input,
                state,
                run,
                self.config.step_timeout_ms,
                &self.application,
                self.skills.as_deref(),
            )
            .await;
        }
        if account.model.trim().is_empty() {
            return Err(Error::new(
                "settings_required",
                "Choose an API endpoint and model",
            ));
        }
        #[cfg(feature = "javascript")]
        if let Some(plugins) = &self.plugins {
            bounded(
                plugins.restore(),
                &run.0.cancel,
                self.config.step_timeout_ms,
            )
            .await?;
        }
        let context = ToolContext::new(self.clone(), run.clone());
        let discovery = bounded(
            discovery::Discovery::open(&context),
            &run.0.cancel,
            self.config.step_timeout_ms,
        )
        .await;
        context.scope.cancel();
        let discovery = discovery?;
        // Ensure any restored interrupted session is closed before appending the
        // next user turn, drop old turns' reasoning traces so history budget is
        // spent on facts and tool results, and scrub any leaked raw tool-call
        // markup from prior snapshots so the model does not imitate it.
        state.close_interrupted_calls();
        state.strip_prior_reasoning();
        state.sanitize_raw_tool_markup();
        state.messages.push(json!({"role":"user","content":input}));
        let env = Dialogue {
            agent: self,
            run,
            account,
            discovery,
        };
        let mut turns = 0;
        let mut turn = Turn::default();
        let answer = env
            .reply(state, &mut turns, self.config.max_steps, false, &mut turn)
            .await?;
        if self.learning != SkillLearning::Off
            && !turn.explicit_skill_write
            && !turn.evidence.is_empty()
            && intent.is_none_or(|i| turn.eligible(i))
            && let Some(skills) = &self.skills
        {
            let result = env.learn(state, skills, &turn.evidence).await;
            run.0.cancel.check()?;
            if let Err(error) = result {
                run.emit(Event::SkillLearningSkipped { error });
            }
        }
        Ok(answer)
    }
    pub(crate) fn can_see_screen(&self) -> bool {
        if self.screen_capture.is_some() {
            let call = CliCall {
                target: "window.screenshot".into(),
                kind: CliTargetKind::SessionCommand,
                params: serde_json::Map::new(),
                session: None,
                label: self.policy.label().map(str::to_owned),
            };
            return self.policy.check(&call).is_ok();
        }
        let Ok(mut call) = self.cli.resolve(CliInput::Command {
            target: "window.screenshot".into(),
            params: serde_json::Map::new(),
            session: None,
        }) else {
            return false;
        };
        call.label = self.policy.label().map(str::to_owned);
        self.policy.check(&call).is_ok()
    }
    fn schemas(&self, child: bool) -> Vec<Value> {
        let command = json!({"anyOf":[{"type":"string"},{"type":"object","properties":{"target":{"type":"string"},"params":{"type":"object"},"session":{"type":"string"}},"required":["target"]}]});
        let mut tools = vec![schema(
            "exec_cli",
            "Execute one app command or a sequential batch. Supply exactly one of command and commands.",
            json!({"command":command,"commands":{"type":"array","items":command,"maxItems":128}}),
            &[],
        )];
        let string = json!({"type":"string"});
        tools.extend(discovery::schemas());
        if self.can_see_screen() {
            tools.push(schema(
                "see_screen",
                "Capture a screenshot of the running application window and attach it as an image so you can visually inspect what is on screen. Prefer this over raw window.screenshot base64 when you need to see the interface or media.",
                json!({
                    "window": {
                        "type": "string",
                        "description": "Optional window instance ID (from window.list). Omit to capture the active window."
                    },
                    "detail": {
                        "type": "string",
                        "enum": ["auto", "low", "high"],
                        "description": "Visual detail level for the model (default: auto)."
                    }
                }),
                &[],
            ));
        }
        if self.search.is_some() {
            tools.push(schema(
                "web_search",
                "Search the configured online source. Return titles, source URLs and snippets.",
                json!({"query":string}),
                &["query"],
            ));
        }
        if self.has_enabled_peers() {
            tools.extend(crate::peer::schemas(child));
        }
        if child {
            return tools;
        }
        tools.extend([
            schema("delegate_task","Give a separate read-only assistant one focused research task and receive its findings.",json!({"goal":string}), &["goal"]),
            schema("set_plan","Create an ordered plan for a multistep request.", json!({"steps":{"type":"array","items":string,"minItems":1,"maxItems":24}}), &["steps"]),
            schema("complete_step","Mark the next 1-based plan step complete after verifying its result.", json!({"step":{"type":"integer","minimum":1}}), &["step"]),
        ]);
        if self.skills.is_some() {
            tools.extend([
                schema(
                    "save_skill",
                    "Create or update a persistent learned skill (reusable workflow or procedure) so future conversations can read and follow it with read_skill. Built-in and developer skills are read-only.",
                    json!({
                        "id": {
                            "type": "string",
                            "description": "Lowercase ASCII slug ([a-z0-9-], max 64 chars), e.g. 'batch-export-workflow'."
                        },
                        "when_to_use": {
                            "type": "string",
                            "description": "Concise trigger describing when to read and apply this skill (max 256 bytes)."
                        },
                        "procedure": {
                            "type": "string",
                            "description": "Clear, reusable step-by-step instructions and caveats (max 4096 bytes). Omit secrets and credentials."
                        }
                    }),
                    &["id", "when_to_use", "procedure"],
                ),
                schema(
                    "delete_skill",
                    "Delete a previously saved learned skill by its ID. Built-in and developer skills are read-only and cannot be deleted.",
                    json!({
                        "id": {
                            "type": "string",
                            "description": "The learned skill ID to remove."
                        }
                    }),
                    &["id"],
                ),
            ]);
        }
        #[cfg(feature = "javascript")]
        if self.plugins.is_some() {
            tools.extend(crate::plugins::schemas());
        }
        tools
    }
    /// Current durable plugin manifests, versions and enabled flags for a host UI.
    #[cfg(feature = "javascript")]
    pub fn list_plugins(&self) -> Result<Value> {
        match &self.plugins {
            Some(plugins) => {
                plugins.refresh()?;
                Ok(plugins.list())
            }
            None => Ok(json!([])),
        }
    }
    #[cfg(feature = "javascript")]
    pub fn run_plugin(
        &self,
        id: String,
        args: Value,
        events: impl Fn(Event) + Send + Sync + 'static,
    ) -> RunHandle {
        let this = self.clone();
        self.launch(events, move |handle| async move {
            let tool = ToolContext::new(this, handle.clone());
            let result = bounded(
                tool.execute(
                    "run_js_plugin",
                    json!({"id":id,"args":args}),
                    &mut Vec::new(),
                ),
                &handle.0.cancel,
                tool.agent.config.step_timeout_ms,
            )
            .await;
            tool.scope.cancel();
            result.map(|v| v.to_string())
        })
    }
}
mod dialogue;
mod discovery;
mod learning;
mod vision;
use dialogue::Dialogue;
pub use learning::SkillStep;
use learning::{Intent, Step, Turn};
pub use vision::{ScreenCapture, ScreenImage};
pub(crate) fn is_read_only_call(call: &CliCall) -> bool {
    matches!(
        call.kind,
        CliTargetKind::EngineQuery
            | CliTargetKind::State
            | CliTargetKind::Catalog
            | CliTargetKind::Help
            | CliTargetKind::Sessions
    ) || (call.kind == CliTargetKind::SessionCommand
        && call.target == "window.screenshot"
        && !call.params.contains_key("output"))
}
pub(crate) fn schema(name: &str, description: &str, props: Value, required: &[&str]) -> Value {
    json!({"type":"function","function":{"name":name,"description":description,"parameters":{"type":"object","properties":props,"required":required,"additionalProperties":false}}})
}
fn limited(v: Value, cap: usize) -> Value {
    let s = v.to_string();
    if s.len() <= cap {
        return v;
    }
    let mut end = cap;
    while !s.is_char_boundary(end) {
        end -= 1
    }
    json!({"truncated":true,"bytes":s.len(),"preview":&s[..end]})
}
#[derive(Clone)]
pub(crate) struct ToolContext {
    pub agent: Agent,
    pub run: RunHandle,
    pub scope: Cancel,
    count: Arc<AtomicU64>,
    read_only: bool,
}
impl ToolContext {
    fn new(agent: Agent, run: RunHandle) -> Self {
        Self {
            agent,
            run,
            scope: Cancel::new(),
            count: Arc::new(AtomicU64::new(0)),
            read_only: false,
        }
    }
    pub(crate) fn emit(&self, event: Event) {
        self.run.emit(event)
    }
    pub(crate) async fn authorize(&self, action: Action) -> Result<()> {
        self.scope.check()?;
        self.run.0.cancel.check()?;
        let decision = match &self.agent.auth {
            Some(auth) => auth.decide(&action),
            None => default_policy(&action, self.agent.automatic_learning()),
        };
        let allow = match decision {
            Decision::Allow => true,
            Decision::Deny => false,
            Decision::Ask => {
                let (tx, rx) = oneshot::channel();
                let id = self.run.0.seq.fetch_add(1, Ordering::Relaxed);
                self.run.0.approvals.lock().unwrap().insert(id, tx);
                struct Pending(RunHandle, u64);
                impl Drop for Pending {
                    fn drop(&mut self) {
                        self.0.0.approvals.lock().unwrap().remove(&self.1);
                    }
                }
                let _pending = Pending(self.run.clone(), id);
                self.emit(Event::AwaitingApproval { id, action });
                bounded(
                    async { Ok(rx.await.unwrap_or(false)) },
                    &self.scope,
                    self.agent.config.step_timeout_ms,
                )
                .await?
            }
        };
        self.scope.check()?;
        self.run.0.cancel.check()?;
        if allow {
            Ok(())
        } else {
            Err(Error::new(
                "permission_denied",
                "Host denied this operation",
            ))
        }
    }
    pub(crate) async fn command(&self, input: CliInput) -> Result<Value> {
        self.command_step(input, None).await
    }
    async fn command_step(&self, input: CliInput, steps: Option<&mut Vec<Step>>) -> Result<Value> {
        if self.count.fetch_add(1, Ordering::Relaxed) >= 128 {
            return Err(Error::new("command_limit", "Command budget exhausted"));
        }
        let mut call = self.agent.cli.resolve(input)?;
        call.label = self.agent.policy.label().map(str::to_owned);
        self.agent.policy.check(&call)?;
        let read_only = is_read_only_call(&call);
        if self.read_only && !read_only {
            return Err(Error::new(
                "permission_denied",
                "Subtasks only have read access",
            ));
        }
        // The legacy help and JSON catalog describe the parent scope.
        // Children have their own query-only, paginated directory.
        if self.read_only && matches!(call.kind, CliTargetKind::Help | CliTargetKind::Catalog) {
            return Err(Error::new(
                "permission_denied",
                "Use search_commands and describe_command for the read-only catalog",
            ));
        }
        self.authorize(Action::Command {
            target: call.target.clone(),
            params: json!(call.params),
            session: call.session.clone(),
            read_only,
        })
        .await?;
        let step = if steps.is_some() && !self.read_only && self.agent.automatic_learning() {
            Step::resolve(&call, read_only, (self.agent.skill_commands)(&call))
        } else {
            None
        };
        let result = self
            .agent
            .cli
            .execute(
                call,
                Arc::new(self.agent.policy.static_rules()),
                self.scope.token.clone(),
            )
            .await;
        if let (Some(steps), Some(step)) = (steps, step) {
            steps.push(match (step, &result) {
                (Step::Preview(target, data), Err(e))
                    if matches!(
                        e.code.as_str(),
                        "validation" | "invalid" | "invalid_arguments" | "conflict"
                    ) =>
                {
                    Step::InvalidPreview(target, data)
                }
                (step, _) => step,
            });
        }
        result
    }
    async fn execute(&self, name: &str, args: Value, steps: &mut Vec<Step>) -> Result<Value> {
        if name == "exec_cli" {
            return match (args.get("command"), args.get("commands")) {
                (Some(v), None) => self.command_step(input(v)?, Some(steps)).await,
                (None, Some(Value::Array(v))) if !v.is_empty() && v.len() <= 128 => {
                    let mut results = vec![];
                    let mut failed = false;
                    for (i, v) in v.iter().enumerate() {
                        if failed {
                            results.push(json!({"index":i,"skipped":true}));
                            continue;
                        }
                        let result = match input(v) {
                            Ok(cmd) => self.command_step(cmd, Some(steps)).await,
                            Err(e) => Err(e),
                        };
                        results.push(match result {
                            Ok(value) => json!({"index":i,"ok":true,"value":limited(value,4096)}),
                            Err(error) => {
                                failed = true;
                                steps.push(Step::Discard);
                                json!({"index":i,"ok":false,"error":error})
                            }
                        });
                    }
                    Ok(json!(results))
                }
                _ => Err(Error::new(
                    "invalid_arguments",
                    "Supply command or 1–128 commands",
                )),
            };
        }
        #[cfg(feature = "javascript")]
        if let Some(p) = &self.agent.plugins {
            return p.execute(self, name, args).await;
        }
        Err(Error::new("unknown_tool", name))
    }
}
fn input(v: &Value) -> Result<CliInput> {
    if let Some(line) = v.as_str() {
        return Ok(CliInput::Line { line: line.into() });
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Command {
        target: String,
        #[serde(default)]
        params: serde_json::Map<String, Value>,
        session: Option<String>,
    }
    let Command {
        target,
        params,
        session,
    } = serde_json::from_value(v.clone()).map_err(|_| {
        Error::new(
            "invalid_command",
            "Expected a line or {target, params, session}",
        )
    })?;
    Ok(CliInput::Command {
        target,
        params,
        session,
    })
}
struct HostedCli(std::sync::Weak<InProcessCli>);
impl HostedCli {
    fn get(&self) -> Result<Arc<InProcessCli>> {
        self.0
            .upgrade()
            .ok_or_else(|| Error::new("cli_unavailable", "Application command host stopped"))
    }
}
impl CommandDispatcher for HostedCli {
    fn catalog(&self) -> Result<Option<AgentCatalog>> {
        Ok(Some(self.get()?.agent_catalog()))
    }
    fn resolve(&self, input: CliInput) -> Result<CliCall> {
        Ok(self.get()?.resolve(input)?)
    }
    fn execute(
        &self,
        call: CliCall,
        policy: Arc<CliPolicy>,
        cancel: Cancellation,
    ) -> Task<'_, Result<Value>> {
        Box::pin(async move { self.get()?.execute(call, policy, cancel).await })
    }
}
struct Installed {
    owner: std::sync::Weak<InProcessCli>,
    agent: Agent,
}
static APPLICATION: OnceLock<Mutex<Option<Installed>>> = OnceLock::new();
/// Obtain the current application's installed assistant.
pub fn current() -> Result<Agent> {
    let cli = bern_adapter_cli::in_process::host::current().ok_or_else(|| {
        Error::new(
            "agent_unavailable",
            "Application command host has not started",
        )
    })?;
    let mut slot = APPLICATION.get_or_init(Default::default).lock().unwrap();
    let owner = Arc::downgrade(&cli);
    let settings = crate::settings();
    if let Some(agent) = slot.as_ref()
        && owner.ptr_eq(&agent.owner)
        && Arc::ptr_eq(&agent.agent.settings, &settings)
    {
        return Ok(agent.agent.clone());
    }
    let agent = Agent::from_settings(
        settings,
        Arc::new(OpenAiCompatible),
        Arc::new(HostedCli(owner.clone())),
    );
    #[cfg(feature = "javascript")]
    let agent = agent.with_plugins(Arc::new(Plugins::application()?));
    *slot = Some(Installed {
        owner,
        agent: agent.clone(),
    });
    Ok(agent)
}
