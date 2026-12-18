#[bern::protocol(namespace = "assistant", version = 1)]
pub mod assistant {
    use bern::prelude::*;

    #[value]
    pub enum ProviderKind {
        #[label(tr! { "zh-Hans" => "API 接口", "en" => "API" })]
        Api,
        #[label(tr! { "zh-Hans" => "Antigravity (agy)", "en" => "Antigravity (agy)" })]
        Agy,
        #[label(tr! { "zh-Hans" => "Claude Code", "en" => "Claude Code" })]
        Claude,
        #[label(tr! { "zh-Hans" => "Codex CLI", "en" => "Codex CLI" })]
        Codex,
        #[label(tr! { "zh-Hans" => "自定义 CLI", "en" => "Custom CLI" })]
        CustomCli,
    }
    #[value]
    pub enum LineKind {
        User,
        Assistant,
        Tool,
        Status,
        Error,
        Reasoning,
        Source,
    }
    #[value]
    pub enum BlockKind {
        Paragraph,
        Title,
        Heading,
        Subheading,
        Code,
        Table,
        Rule,
    }
    #[value]
    pub struct Cell {
        pub id: i64,
        pub width: i64,
        #[content]
        pub text: String,
    }
    #[value]
    pub struct TableRow {
        pub id: i64,
        pub header: bool,
        pub cells: Vec<Cell>,
    }
    #[value]
    pub struct MarkdownBlock {
        pub id: i64,
        pub kind: BlockKind,
        #[content]
        pub marker: String,
        #[content]
        pub text: String,
        pub rows: Vec<TableRow>,
    }
    #[value]
    pub struct Line {
        pub id: i64,
        pub kind: LineKind,
        pub expanded: bool,
        pub blocks: Vec<MarkdownBlock>,
        #[content]
        pub title: String,
        #[content]
        pub text: String,
    }
    #[value]
    pub struct ScanPage {
        pub job: i64,
        pub next_cursor: i64,
        pub done: bool,
        pub files: Vec<String>,
    }
    #[state]
    pub struct State {
        pub provider: ProviderKind,
        pub cli_supported: bool,
        #[content]
        pub endpoint: String,
        #[content]
        pub model: String,
        #[content]
        pub cli_command: String,
        #[content]
        pub detected_agy: String,
        #[content]
        pub detected_claude: String,
        #[content]
        pub detected_codex: String,
        pub profile_rev: i64,
        pub has_key: bool,
        #[content]
        pub notice: String,
        pub busy: bool,
        pub chatting: bool,
        pub empty: bool,
        pub lines: Vec<Line>,
        pub last_id: i64,
        pub scroll_tick: i64,
        pub sent: i64,
        pub saved: i64,
        pub approval: bool,
        #[content]
        pub approval_text: String,
    }
    #[commands]
    pub trait Commands {
        fn save(
            &mut self,
            provider: ProviderKind,
            endpoint: String,
            model: String,
            cli_command: String,
            key: String,
        ) -> Result<(), CommandError>;
        fn test(
            &mut self,
            provider: ProviderKind,
            endpoint: String,
            model: String,
            cli_command: String,
            key: String,
        ) -> Result<(), CommandError>;
        fn clear_key(&mut self) -> Result<(), CommandError>;
        fn ask(&mut self, prompt: String) -> Result<(), CommandError>;
        fn cancel(&mut self) -> Result<(), CommandError>;
        fn approve(&mut self, allow: bool) -> Result<(), CommandError>;
        fn new_chat(&mut self) -> Result<(), CommandError>;
        fn set_reasoning_open(&mut self, id: i64, expanded: bool) -> Result<(), CommandError>;
        /// Start indexing the bundled sample filenames. Returns a job number immediately.
        /// Call scan_results(job, cursor=0), then use next_cursor until done.
        fn begin_scan(&mut self) -> Result<i64, CommandError>;
        /// Append a short note to the current workspace and return its number.
        fn add_note(&mut self, text: String) -> Result<i64, CommandError>;
    }
    #[queries]
    pub trait Queries {
        /// Search the sample catalog by title, genre or release year; use an empty query to list all titles.
        fn find_titles(&self, text: String, answer: Answer<Vec<String>>);
        /// Read the next page of indexed sample filenames, waiting for the next batch if needed.
        fn scan_results(&self, job: i64, cursor: i64, answer: Answer<ScanPage>);
        /// List numbered notes in this workspace.
        fn list_notes(&self, answer: Answer<Vec<String>>);
    }
}
