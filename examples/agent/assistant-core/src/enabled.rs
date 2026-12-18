use super::*;
use bern::agent::{self, Action, Decision, Draft, Event, KeyChange, Provider};

fn to_provider(kind: &ProviderKind) -> Provider {
    match kind {
        ProviderKind::Api => Provider::Api,
        ProviderKind::Agy => Provider::Agy,
        ProviderKind::Claude => Provider::Claude,
        ProviderKind::Codex => Provider::Codex,
        ProviderKind::CustomCli => Provider::CustomCli,
    }
}

fn from_provider(provider: Provider) -> ProviderKind {
    match provider {
        Provider::Api => ProviderKind::Api,
        Provider::Agy => ProviderKind::Agy,
        Provider::Claude => ProviderKind::Claude,
        Provider::Codex => ProviderKind::Codex,
        Provider::CustomCli => ProviderKind::CustomCli,
    }
}
#[derive(Default)]
pub(super) struct Chat {
    session: agent::Session,
    run: Option<agent::RunHandle>,
    test: Option<agent::Cancel>,
    approval_id: Option<u64>,
    reply_id: Option<i64>,
    reasoning_id: Option<i64>,
    pub(super) dirty_markdown: std::collections::BTreeSet<usize>,
    web_calls: std::collections::BTreeMap<String, usize>,
    cited: std::collections::BTreeSet<String>,
}

fn error(e: agent::Error) -> CommandError {
    CommandError::new(e.code, e.message)
}
impl AssistantEngine {
    pub(super) fn refresh_profile(&mut self) {
        if let Ok(view) = agent::settings().load() {
            self.state.provider = from_provider(view.provider);
            self.state.cli_supported = view.cli_supported;
            self.state.endpoint = view.base_url;
            self.state.model = view.model;
            self.state.cli_command = view.cli_command;
            self.state.has_key = view.has_key;
            if view.cli_supported {
                self.state.detected_agy = agent::detect_cli(Provider::Agy).unwrap_or_default();
                self.state.detected_claude =
                    agent::detect_cli(Provider::Claude).unwrap_or_default();
                self.state.detected_codex = agent::detect_cli(Provider::Codex).unwrap_or_default();
            }
            self.state.profile_rev += 1;
        }
    }
    fn draft(
        &self,
        provider: ProviderKind,
        endpoint: String,
        model: String,
        cli_command: String,
        key: String,
    ) -> Result<Draft, CommandError> {
        let current = agent::settings().load().map_err(error)?;
        let provider = to_provider(&provider);
        let endpoint = if endpoint.trim().is_empty() {
            current.base_url
        } else {
            endpoint
        };
        let key = if !key.is_empty() {
            KeyChange::Replace(key)
        } else if current.has_key {
            KeyChange::Keep
        } else {
            KeyChange::Clear
        };
        Ok(Draft {
            provider,
            base_url: endpoint,
            model: if !provider.is_cli() && model.trim().is_empty() {
                current.model
            } else {
                model
            },
            cli_command,
            key,
        })
    }
    pub(super) fn save_settings(
        &mut self,
        provider: ProviderKind,
        endpoint: String,
        model: String,
        cli_command: String,
        key: String,
    ) -> Result<(), CommandError> {
        let draft = self.draft(provider, endpoint, model, cli_command, key)?;
        let previous = (
            self.state.provider.clone(),
            self.state.endpoint.clone(),
            self.state.cli_command.clone(),
        );
        agent::settings().save(&draft).map_err(error)?;
        self.refresh_profile();
        if (
            self.state.provider.clone(),
            self.state.endpoint.clone(),
            self.state.cli_command.clone(),
        ) != previous
        {
            self.chat.session = agent::Session::default();
            self.state.lines.clear();
            self.state.empty = true;
        }
        self.state.saved += 1;
        self.state.notice = "配置已保存".into();
        Ok(())
    }
    pub(super) fn test_settings(
        &mut self,
        provider: ProviderKind,
        endpoint: String,
        model: String,
        cli_command: String,
        key: String,
    ) -> Result<(), CommandError> {
        let draft = self.draft(provider, endpoint, model, cli_command, key)?;
        let sink = self.sink();
        self.state.busy = true;
        self.state.notice = "正在测试连接…".into();
        self.chat.test = Some(agent::settings().test_draft(draft, move |result| {
            sink(Update::Agent(match result {
                Ok(()) => Event::Completed {
                    text: "连接成功".into(),
                },
                Err(e) if e.code == "cancelled" => Event::Cancelled,
                Err(error) => Event::Failed { error },
            }))
        }));
        Ok(())
    }
    pub(super) fn delete_key(&mut self) -> Result<(), CommandError> {
        agent::settings()
            .save(&Draft {
                provider: to_provider(&self.state.provider),
                base_url: self.state.endpoint.clone(),
                model: self.state.model.clone(),
                cli_command: self.state.cli_command.clone(),
                key: KeyChange::Clear,
            })
            .map_err(error)?;
        self.refresh_profile();
        self.state.saved += 1;
        self.state.notice = "已清除密钥".into();
        Ok(())
    }
    pub(super) fn start_chat(&mut self, prompt: String) -> Result<(), CommandError> {
        let prompt = prompt.trim();
        if prompt.is_empty() {
            return Ok(());
        }
        let agent = agent::current()
            .map_err(error)?
            .with_deepseek_web_api()
            .with_permissions(
                agent::CliPolicy::allow_only([
                    "help",
                    "assistant.find_titles",
                    "assistant.begin_scan",
                    "assistant.scan_results",
                    "assistant.list_notes",
                    "assistant.add_note",
                ]),
                |action: &Action| match action {
                    Action::WebSearch { source, .. } if source == "DeepSeek" => Decision::Allow,
                    Action::Command { target, .. } if target == "assistant.add_note" => {
                        Decision::Ask
                    }
                    Action::Command {
                        read_only: true, ..
                    } => Decision::Allow,
                    Action::Command { target, .. } if target == "assistant.begin_scan" => {
                        Decision::Allow
                    }
                    _ => Decision::Deny,
                },
            );
        self.state.notice.clear();
        self.state.sent += 1;
        self.state.busy = true;
        self.state.chatting = true;
        self.line(LineKind::User, "", prompt);
        self.chat.reply_id = None;
        self.chat.reasoning_id = None;
        let sink = self.sink();
        self.chat.run = Some(agent.start_in(self.chat.session.clone(), prompt, move |e| {
            sink(Update::Agent(e))
        }));
        Ok(())
    }
    pub(super) fn stop_chat(&mut self) {
        if let Some(h) = &self.chat.run {
            h.cancel();
        }
        if let Some(h) = &self.chat.test {
            h.cancel();
        }
    }
    pub(super) fn respond(&mut self, allow: bool) -> Result<(), CommandError> {
        let ok = self
            .chat
            .approval_id
            .take()
            .zip(self.chat.run.as_ref())
            .is_some_and(|(id, r)| r.respond(id, allow));
        self.state.approval = false;
        self.state.approval_text.clear();
        if ok {
            Ok(())
        } else {
            Err(CommandError::new("approval_expired", "请求已结束"))
        }
    }
    fn finish(&mut self) {
        self.state.busy = false;
        self.state.chatting = false;
        self.state.approval = false;
        self.state.approval_text.clear();
        self.chat.run = None;
        self.chat.test = None;
        self.chat.approval_id = None;
        self.chat.reply_id = None;
        self.chat.reasoning_id = None;
    }
    fn append_delta(&mut self, id: Option<i64>, kind: LineKind, text: String) -> Option<i64> {
        if text.is_empty() {
            return id;
        }
        self.state.notice.clear();
        if let Some(index) = id.and_then(|id| self.state.lines.iter().rposition(|r| r.id == id)) {
            let row = &mut self.state.lines[index];
            row.text.push_str(&text);
            self.chat.dirty_markdown.insert(index);
            if !matches!(kind, LineKind::Reasoning) || row.expanded {
                self.state.scroll_tick += 1;
            }
            id
        } else {
            self.chat.dirty_markdown.insert(self.state.lines.len());
            Some(self.line(kind, "", text))
        }
    }

    pub(super) fn handle(&mut self, e: Event) {
        match e {
            Event::Thinking { .. } => {
                self.chat.web_calls.clear();
                self.chat.cited.clear();
                self.chat.reply_id = None;
                self.chat.reasoning_id = None;
                self.state.notice = "思考中…".into();
            }
            Event::ReasoningStepDone => self.chat.reasoning_id = None,
            Event::WebToolProgress {
                id,
                action,
                detail,
                status,
            } => {
                let name = match action.as_str() {
                    "search" => "联网搜索",
                    "find_in_page" => "页内查找",
                    _ => "阅读网页",
                };
                let title = match status.as_str() {
                    "failed" => format!("{name}失败"),
                    "running" => format!("{name}中…"),
                    _ => name.into(),
                };
                if let Some(&index) = self.chat.web_calls.get(&id) {
                    let row = &mut self.state.lines[index];
                    row.title = title;
                    if !detail.is_empty() {
                        row.text = detail;
                    }
                } else {
                    self.chat.web_calls.insert(id, self.state.lines.len());
                    self.line(LineKind::Tool, title, detail);
                }
                self.state.notice.clear();
            }
            Event::WebSource { title, url } | Event::UrlCitation { title, url, .. } => {
                if self.chat.cited.insert(url.clone()) {
                    self.line(LineKind::Source, "来源", markdown::link(&title, &url));
                }
            }
            Event::ReasoningDelta { text } => {
                self.chat.reasoning_id =
                    self.append_delta(self.chat.reasoning_id, LineKind::Reasoning, text);
            }
            Event::TextDelta { text } => {
                self.chat.reply_id =
                    self.append_delta(self.chat.reply_id, LineKind::Assistant, text);
            }
            Event::ToolStarted { name } => {
                self.state.notice = format!("执行 {name}…");
            }
            Event::ToolFinished { name, ok } => {
                self.state.approval = false;
                self.chat.approval_id = None;
                if !ok {
                    self.line(LineKind::Error, name, "工具调用失败");
                }
            }
            Event::PlanChanged { plan } => {
                self.line(
                    LineKind::Status,
                    "计划",
                    plan.steps
                        .iter()
                        .enumerate()
                        .map(|(i, s)| format!("{} {s}", if i < plan.completed { "✓" } else { "·" }))
                        .collect::<Vec<_>>()
                        .join("\n"),
                );
            }
            Event::SubtaskStarted { goal } => {
                self.line(LineKind::Tool, "delegate_task", goal);
            }
            Event::SubtaskFinished { goal, ok } => {
                self.line(
                    LineKind::Status,
                    if ok {
                        "子任务完成"
                    } else {
                        "子任务结束"
                    },
                    goal,
                );
            }
            Event::ContextCompacted { messages } => {
                self.line(LineKind::Status, "上下文摘要", format!("{messages} 条消息"));
            }
            Event::AwaitingApproval {
                id,
                action: Action::Command { target, params, .. },
            } => {
                self.chat.approval_id = Some(id);
                self.state.approval = true;
                self.state.approval_text = format!("{target}\n{params}");
                self.state.notice = "等待确认".into();
            }
            Event::Completed { text } => {
                if self.chat.test.is_some() {
                    self.state.notice = text;
                } else {
                    if let Some(index) = self
                        .chat
                        .reply_id
                        .and_then(|id| self.state.lines.iter().rposition(|r| r.id == id))
                    {
                        if self.state.lines[index].text != text {
                            self.state.lines[index].text = text;
                            self.chat.dirty_markdown.insert(index);
                        }
                    } else if !text.is_empty() {
                        self.chat.dirty_markdown.insert(self.state.lines.len());
                        self.line(LineKind::Assistant, "", text);
                    }
                    self.state.notice.clear();
                }
                self.finish();
            }
            Event::Failed { error } => {
                let msg = match error.code.as_str() {
                    "authentication" => "API 鉴权失败，请在助手设置中检查密钥。".into(),
                    "model_or_endpoint" | "settings_required" => {
                        "请在助手设置中检查模型和地址。".into()
                    }
                    _ => error.to_string(),
                };
                if self.state.chatting {
                    self.line(LineKind::Error, "请求失败", &msg);
                }
                self.state.notice = msg;
                self.finish();
            }
            Event::Cancelled => {
                if self.state.chatting {
                    self.line(LineKind::Status, "已停止", "");
                }
                self.state.notice = "已停止".into();
                self.finish();
            }
            _ => {}
        }
    }
}
