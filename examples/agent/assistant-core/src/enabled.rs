use assistant_protocol::assistant::{self, State};
use bern::{
    CommandError,
    agent::{self, Draft, Event, KeyChange, RunHandle},
};
use std::sync::mpsc;
enum Operation {
    Chat(RunHandle),
    Test(agent::Cancel),
}
pub struct AssistantEngine {
    state: State,
    session: agent::Session,
    run: Option<Operation>,
    events: mpsc::Sender<Event>,
    incoming: mpsc::Receiver<Event>,
}
impl Default for AssistantEngine {
    fn default() -> Self {
        let (events, incoming) = mpsc::channel();
        let mut engine = Self {
            state: State {
                endpoint: String::new(),
                model: String::new(),
                has_key: false,
                reply: String::new(),
                busy: false,
            },
            session: agent::Session::default(),
            run: None,
            events,
            incoming,
        };
        engine.wake_settings();
        engine
    }
}
fn error(e: agent::Error) -> CommandError {
    CommandError::new(e.code, e.message)
}
impl AssistantEngine {
    fn draft(&self, endpoint: String, model: String, key: String) -> Result<Draft, CommandError> {
        let current = agent::settings().load().map_err(error)?;
        let endpoint = if endpoint.is_empty() {
            current.base_url.clone()
        } else {
            endpoint
        };
        let key = if !key.is_empty() {
            KeyChange::Replace(key)
        } else if !current.has_key {
            KeyChange::Clear
        } else {
            KeyChange::Keep
        };
        Ok(Draft {
            base_url: endpoint,
            model: if model.is_empty() {
                current.model
            } else {
                model
            },
            key,
        })
    }
    fn sink(&self) -> impl Fn(Event) + Send + Sync + 'static {
        let tx = self.events.clone();
        let wake = bern::wake::waker();
        move |e| {
            let _ = tx.send(e);
            if let Some(w) = &wake {
                w.wake();
            }
        }
    }
}
impl assistant::Commands for AssistantEngine {
    fn save(&mut self, endpoint: String, model: String, key: String) -> Result<(), CommandError> {
        let d = self.draft(endpoint, model, key)?;
        let settings = agent::settings();
        let previous = settings.load().map_err(error)?.base_url;
        settings.save(&d).map_err(error)?;
        if previous != settings.load().map_err(error)?.base_url {
            self.session = agent::Session::default();
        }
        self.state.reply = "Saved".into();
        self.wake_settings();
        Ok(())
    }
    fn test(&mut self, endpoint: String, model: String, key: String) -> Result<(), CommandError> {
        if self.state.busy {
            return Err(CommandError::new("busy", "Another operation is running"));
        }
        let d = self.draft(endpoint, model, key)?;
        let settings = agent::settings();
        let sink = self.sink();
        self.state.busy = true;
        let test = settings.test_draft(d, move |result| {
            sink(match result {
                Ok(()) => Event::Completed {
                    text: "Connected".into(),
                },
                Err(error) if error.code == "cancelled" => Event::Cancelled,
                Err(error) => Event::Failed { error },
            })
        });
        self.run = Some(Operation::Test(test));
        Ok(())
    }
    fn clear_key(&mut self) -> Result<(), CommandError> {
        let settings = agent::settings();
        let v = settings.load().map_err(error)?;
        settings
            .save(&Draft {
                base_url: v.base_url,
                model: v.model,
                key: KeyChange::Clear,
            })
            .map_err(error)?;
        self.wake_settings();
        Ok(())
    }
    fn ask(&mut self, prompt: String) -> Result<(), CommandError> {
        if self.state.busy {
            return Err(CommandError::new("busy", "Another operation is running"));
        }
        let agent = agent::current()
            .map_err(error)?
            .with_web_search(std::sync::Arc::new(
                agent::SearchService::wikipedia("en").map_err(error)?,
            ))
            .with_permissions(
                agent::CliPolicy::allow_only(["help", "state"]).allow_state_only(["busy"]),
                |a: &agent::Action| match a {
                    agent::Action::Command {
                        read_only: true, ..
                    } => agent::Decision::Allow,
                    agent::Action::WebSearch { .. } => agent::Decision::Allow,
                    _ => agent::Decision::Deny,
                },
            );
        self.state.reply.clear();
        self.state.busy = true;
        self.run = Some(Operation::Chat(agent.start_in(
            self.session.clone(),
            prompt,
            self.sink(),
        )));
        Ok(())
    }
    fn cancel(&mut self) -> Result<(), CommandError> {
        if let Some(r) = &self.run {
            match r {
                Operation::Chat(r) => r.cancel(),
                Operation::Test(t) => t.cancel(),
            }
        }
        Ok(())
    }
}
impl AssistantEngine {
    fn wake_settings(&mut self) {
        if let Ok(s) = agent::settings().load() {
            self.state.endpoint = s.base_url;
            self.state.model = s.model;
            self.state.has_key = s.has_key
        }
    }
}
impl assistant::Engine for AssistantEngine {
    fn state(&self) -> &State {
        &self.state
    }
    fn wake(&mut self) {
        if self.state.endpoint.is_empty() {
            self.wake_settings()
        }
        while let Ok(e) = self.incoming.try_recv() {
            match e {
                Event::TextDelta { text } => self.state.reply.push_str(&text),
                Event::Completed { text } => {
                    self.state.reply = text;
                    self.state.busy = false;
                    self.run = None;
                }
                Event::Failed { error } => {
                    self.state.reply = error.to_string();
                    self.state.busy = false;
                    self.run = None;
                }
                Event::Cancelled => {
                    self.state.reply = "Cancelled".into();
                    self.state.busy = false;
                    self.run = None;
                }
                _ => {}
            }
        }
    }
}
