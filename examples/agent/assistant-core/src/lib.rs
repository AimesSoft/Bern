//! A single-window assistant with a private sample catalog and session notes.
use assistant_protocol::assistant::{self, Line, LineKind, ProviderKind, ScanPage, State};
use bern::{
    CommandError,
    prelude::Answer,
    query::{Clock, SystemClock},
};
use std::{cell::RefCell, sync::mpsc};

#[cfg(not(feature = "bern-agent"))]
mod disabled;
#[cfg(feature = "bern-agent")]
mod enabled;
#[cfg(feature = "bern-agent")]
mod markdown;
#[cfg(feature = "bern-agent")]
use enabled::Chat;

const TITLES: &[&str] = &[
    "雾港来信 / Letters from Fog Harbor · 悬疑 / Mystery · 2022",
    "轨道花园 / Orbital Garden · 科幻 / Science fiction · 2024",
    "风起纸镇 / Paper Town · 日常 / Slice of life · 2021",
    "昼夜邮局 / Midnight Post · 奇幻 / Fantasy · 2023",
    "蓝色边界 / Blue Meridian · 科幻 / Science fiction · 2025",
    "山脊之后 / Beyond the Ridge · 冒险 / Adventure · 2020",
];
const FILES: &[&str] = &[
    "Orbital Garden S01E01.mkv",
    "Orbital Garden S01E02.mkv",
    "Orbital Garden S01E02 (copy).mkv",
    "Orbital Garden S01E04.mkv",
    "Orbital Garden SP01.mkv",
    "Orbital Garden S02E01.mkv",
];
const PAGE: usize = 2;
enum Update {
    #[cfg(feature = "bern-agent")]
    Agent(bern::agent::Event),
    Batch(i64, usize),
    Output(String, String),
}
struct Scan {
    id: i64,
    ready: usize,
    waiting: RefCell<Vec<(usize, Answer<ScanPage>)>>,
}
impl Scan {
    fn page(&self, cursor: usize) -> ScanPage {
        let end = (cursor + PAGE).min(self.ready);
        ScanPage {
            job: self.id,
            next_cursor: end as i64,
            done: end == FILES.len(),
            files: FILES[cursor..end].iter().map(|s| s.to_string()).collect(),
        }
    }
}
pub struct AssistantEngine {
    state: State,
    #[cfg(feature = "bern-agent")]
    chat: Chat,
    notes: Vec<String>,
    scan: Option<Scan>,
    job_seq: i64,
    clock: SystemClock,
    events: mpsc::Sender<Update>,
    incoming: mpsc::Receiver<Update>,
}
impl Default for AssistantEngine {
    fn default() -> Self {
        let (events, incoming) = mpsc::channel();
        let mut engine = Self {
            state: State {
                provider: ProviderKind::Api,
                cli_supported: false,
                endpoint: String::new(),
                model: String::new(),
                cli_command: String::new(),
                detected_agy: String::new(),
                detected_claude: String::new(),
                detected_codex: String::new(),
                profile_rev: 0,
                has_key: false,
                notice: String::new(),
                busy: false,
                chatting: false,
                empty: true,
                lines: vec![],
                last_id: 0,
                scroll_tick: 0,
                sent: 0,
                saved: 0,
                approval: false,
                approval_text: String::new(),
            },
            #[cfg(feature = "bern-agent")]
            chat: Chat::default(),
            notes: vec![],
            scan: None,
            job_seq: 0,
            clock: SystemClock::new(),
            events,
            incoming,
        };
        engine.refresh_profile();
        engine
    }
}
impl AssistantEngine {
    fn sink(&self) -> impl Fn(Update) + Send + Sync + 'static {
        let tx = self.events.clone();
        let wake = bern::wake::waker();
        move |e| {
            if tx.send(e).is_ok()
                && let Some(w) = &wake
            {
                w.wake();
            }
        }
    }
    fn line(&mut self, kind: LineKind, title: impl Into<String>, text: impl Into<String>) -> i64 {
        self.state.last_id += 1;
        self.state.lines.push(Line {
            id: self.state.last_id,
            blocks: Vec::new(),
            expanded: matches!(kind, LineKind::Reasoning),
            kind,
            title: title.into(),
            text: text.into(),
        });
        self.state.empty = false;
        self.state.scroll_tick += 1;
        self.state.last_id
    }
    fn stop_scan(&mut self) {
        if let Some(scan) = self.scan.take() {
            for (_, answer) in scan.waiting.into_inner() {
                answer.fail(CommandError::new("scan_closed", "Scan closed"));
            }
        }
    }
    fn deliver(&self, scan: &Scan, cursor: usize, answer: Answer<ScanPage>) {
        if answer.is_cancelled() {
            return;
        }
        let page = scan.page(cursor);
        (self.sink())(Update::Output(
            format!("scan_results #{} · {}", scan.id, cursor),
            page.files.join("  ·  "),
        ));
        answer.ok(page);
    }
    fn batch(&mut self, id: i64, index: usize) {
        let Some(scan) = self.scan.as_mut().filter(|s| s.id == id) else {
            return;
        };
        let end = (index + PAGE).min(FILES.len());
        if end <= scan.ready {
            return;
        }
        let start = scan.ready;
        scan.ready = end;
        let waiting = scan.waiting.take();
        self.line(
            LineKind::Tool,
            format!("scan #{id}   {end}/{}", FILES.len()),
            FILES[start..end].join("  ·  "),
        );
        let scan = self.scan.as_ref().unwrap();
        for (cursor, answer) in waiting {
            self.deliver(scan, cursor, answer);
        }
    }
    fn begin_index(&mut self) -> i64 {
        if let Some(scan) = &self.scan
            && scan.ready < FILES.len()
        {
            return scan.id;
        }
        self.job_seq += 1;
        let id = self.job_seq;
        self.scan = Some(Scan {
            id,
            ready: 0,
            waiting: Default::default(),
        });
        self.line(LineKind::Tool, "begin_scan", format!("job #{id}"));
        // A paced fixture makes incremental results reproducible without touching user files.
        for (n, index) in (0..FILES.len()).step_by(PAGE).enumerate() {
            let sink = self.sink();
            self.clock.after_ms(
                600 + 1200 * n as u64,
                Box::new(move || sink(Update::Batch(id, index))),
            );
        }
        id
    }
    fn available(&self) -> Result<(), CommandError> {
        if self.state.busy {
            Err(CommandError::new("busy", "请先停止当前任务"))
        } else {
            Ok(())
        }
    }
}
impl assistant::Commands for AssistantEngine {
    fn ask(&mut self, prompt: String) -> Result<(), CommandError> {
        self.available()?;
        self.start_chat(prompt)
    }
    fn cancel(&mut self) -> Result<(), CommandError> {
        self.stop_chat();
        self.stop_scan();
        Ok(())
    }
    fn save(
        &mut self,
        provider: ProviderKind,
        endpoint: String,
        model: String,
        cli_command: String,
        key: String,
    ) -> Result<(), CommandError> {
        self.available()?;
        let result = self.save_settings(provider, endpoint, model, cli_command, key);
        if let Err(e) = &result {
            self.state.notice = e.message.clone();
        }
        result
    }
    fn test(
        &mut self,
        provider: ProviderKind,
        endpoint: String,
        model: String,
        cli_command: String,
        key: String,
    ) -> Result<(), CommandError> {
        self.available()?;
        self.test_settings(provider, endpoint, model, cli_command, key)
    }
    fn clear_key(&mut self) -> Result<(), CommandError> {
        self.available()?;
        self.delete_key()
    }
    fn approve(&mut self, allow: bool) -> Result<(), CommandError> {
        self.respond(allow)
    }
    fn set_reasoning_open(&mut self, id: i64, expanded: bool) -> Result<(), CommandError> {
        let row = self
            .state
            .lines
            .iter_mut()
            .find(|row| row.id == id && matches!(row.kind, LineKind::Reasoning))
            .ok_or_else(|| CommandError::new("unknown_line", "Thinking section not found"))?;
        row.expanded = expanded;
        Ok(())
    }
    fn new_chat(&mut self) -> Result<(), CommandError> {
        self.available()?;
        self.stop_scan();
        #[cfg(feature = "bern-agent")]
        {
            self.chat = Chat::default();
        }
        self.state.lines.clear();
        self.state.empty = true;
        self.state.notice.clear();
        Ok(())
    }
    fn begin_scan(&mut self) -> Result<i64, CommandError> {
        Ok(self.begin_index())
    }
    fn add_note(&mut self, text: String) -> Result<i64, CommandError> {
        let text = text.trim();
        if text.is_empty() || text.len() > 2048 || self.notes.len() >= 128 {
            return Err(CommandError::new(
                "invalid_note",
                "备忘录已满或内容超出限制",
            ));
        }
        self.notes.push(text.into());
        let id = self.notes.len() as i64;
        self.line(LineKind::Tool, format!("add_note #{id}"), text);
        Ok(id)
    }
}
impl assistant::Queries for AssistantEngine {
    fn find_titles(&self, text: String, answer: Answer<Vec<String>>) {
        let query = text.trim().to_lowercase();
        let found: Vec<_> = TITLES
            .iter()
            .filter(|s| s.to_lowercase().contains(&query))
            .map(|s| s.to_string())
            .collect();
        (self.sink())(Update::Output(
            format!("find_titles  {text}"),
            if found.is_empty() {
                "∅".into()
            } else {
                found.join("\n")
            },
        ));
        answer.ok(found);
    }
    fn list_notes(&self, answer: Answer<Vec<String>>) {
        let notes: Vec<_> = self
            .notes
            .iter()
            .enumerate()
            .map(|(i, s)| format!("{} · {s}", i + 1))
            .collect();
        (self.sink())(Update::Output(
            "list_notes".into(),
            if notes.is_empty() {
                "∅".into()
            } else {
                notes.join("\n")
            },
        ));
        answer.ok(notes);
    }
    fn scan_results(&self, job: i64, cursor: i64, answer: Answer<ScanPage>) {
        let Some(scan) = self.scan.as_ref().filter(|s| s.id == job) else {
            return answer.fail(CommandError::new("unknown_job", "Start a scan first"));
        };
        let Ok(cursor) = usize::try_from(cursor) else {
            return answer.fail(CommandError::new(
                "invalid_cursor",
                "Use the previous next_cursor",
            ));
        };
        if cursor > scan.ready {
            return answer.fail(CommandError::new(
                "invalid_cursor",
                "Use the previous next_cursor",
            ));
        }
        if cursor < scan.ready || scan.ready == FILES.len() {
            self.deliver(scan, cursor, answer);
        } else {
            let mut waiting = scan.waiting.borrow_mut();
            waiting.retain(|(_, a)| !a.is_cancelled());
            if waiting.len() < 32 {
                waiting.push((cursor, answer));
            } else {
                answer.fail(CommandError::new("busy", "Too many pending reads"));
            }
        }
    }
}
impl assistant::Engine for AssistantEngine {
    fn state(&self) -> &State {
        &self.state
    }
    fn wake(&mut self) {
        if self.state.profile_rev == 0 {
            self.refresh_profile();
        }
        while let Ok(update) = self.incoming.try_recv() {
            match update {
                #[cfg(feature = "bern-agent")]
                Update::Agent(e) => self.handle(e),
                Update::Batch(id, index) => self.batch(id, index),
                Update::Output(title, body) => {
                    self.line(LineKind::Tool, title, body);
                }
            }
        }
        #[cfg(feature = "bern-agent")]
        for index in std::mem::take(&mut self.chat.dirty_markdown) {
            let row = &mut self.state.lines[index];
            row.blocks = markdown::blocks(&row.text);
        }
    }
}
